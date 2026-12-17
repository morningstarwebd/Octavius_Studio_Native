# G. MIGRATION DEPENDENCY GRAPH · H. RISK & COMPATIBILITY · I. VALIDATION PLAN · J. ROADMAP

---

## G. Migration dependency graph

### G.1 Graph (edges = "must be done before")

```
[G0: CI gates + baseline commit/hardware record]  (R-17)
   │
   ├─► [G1: Tier-0 deletions]  (D-01…D-10, R-18)
   │      transit vendor ─► cpal relocated
   │      craft-audio ─► WAV I/O replacement ─► craft-media, craft-xml, craft-docpath deleted
   │      empty stubs/dirs, curves-wasm, verify artifacts
   │      NO product behaviour change; gate = build + existing tests green
   │
   ├─► [G2: Text single owner]  (R-03)
   │      golden fixtures ─► Skia feature parity + tests on Skia ─► legacy painter deleted
   │
   ├─► [G3: State single owner] (R-12)
   │      inventory TS-only commands ─► Rust parity ─► optimistic patch layer ─► TS reducer deleted
   │
   ├─► [G4: Effects/transitions single manifest] (R-06)
   │      manifest ─► codegen (Rust/TS/WGSL/preflight) ─► parity tests ─► old lists deleted
   │
   ├─► [G5: Media pipeline consolidation] (R-01)
   │      GStreamer export provider (flag) ─► frame-identity/seek parity ─► export default
   │      ─► per-frame FFmpeg decode deleted
   │
   ├─► [G6: Audio consolidation] (R-02)
   │      MixPlan extraction ─► live/offline null-test ─► one DSP stack
   │      ─► loudness/true-peak measurement stage ─► optional limiter
   │      ─► audio_session decomposition
   │
   ├─► [G7: Frame contract + colour] (R-04, R-05)
   │      canonical frame contract doc ─► FP16 GPU + f32 CPU intermediates
   │      ─► OCIO input/working/display transforms ─► float grade implementation
   │      ─► GPU authoritative ─► CPU kernels retired
   │      (G5 and G6 may proceed in parallel; G7 depends on G5 for decode metadata,
   │       and on G6 only for audio-unrelated work)
   │
   ├─► [G8: Captions] (R-07)
   │      metric harness ─► aligner integration ─► interpolation heuristics deleted
   │
   ├─► [G9: Masking] (R-08)
   │      ort crate swap + parity ─► metric harness ─► refine/tracking evaluation
   │
   ├─► [G10: Playback/preview] (R-11)
   │      GStreamer clock spike vs release-build qualification ─► one presentation path
   │      ─► preview cache keep/delete decision
   │
   └─► [G11: Spikes, no commitment yet]
          Git/gix VCS (R-09) · SQLite persistence (R-10) · OTIO (R-14)
          GStreamer clock (R-11) · OpenCV mask ops (R-08) · Skia paragraph feature (R-03)
```

### G.2 Critical path and ordering constraints

- **G0 first, always.** Deleting 478k lines without a test/build gate is reckless. CI is the only validator for Tier 0.
- **G1 is independent of everything else** and yields the largest line reduction with zero behaviour change. Do it immediately after G0.
- **G7 (colour/precision) depends on G5** only for carrying decode `ColorInfo`; it does not depend on G6/G8/G9.
- **G7 must not start before the canonical frame contract is written** — a texture-format swap without the contract repeats the original mistake.
- **G10 depends on G5** (GStreamer export provider proves the pipeline can own timing) and on a release-build qualification (the only historical numbers are debug exe + 320×240 fixture, `docs/DESKTOP_PLAYBACK_RUNTIME_QUALIFICATION.md`).
- **G11 spikes produce a decision, not a migration**; no production code changes in those spikes beyond feature flags.

### G.3 What becomes obsolete after each node

| After | Becomes obsolete |
|---|---|
| G1 | `transit-*` (36 crates), `craft-audio`, `craft-media`, `craft-xml`, `craft-docpath`, stub dirs, unused `curves-wasm` |
| G2 | legacy text painter, legacy test default, `ab_glyph` measure path |
| G3 | TS reducer/commands/factories twin |
| G4 | hand-maintained transition/effect lists, generated `transitions_registry.rs`, duplicated TS catalogs |
| G5 | FFmpeg per-frame decode path; `craft-media` already gone; possible reduction in custom preview buffering |
| G6 | `soundcraft-dsp` separate stack, duplicated audio drivers, duplicated decode/resample in `audio_session.rs` |
| G7 | u8 grading path, duplicate GPU grading shader, 8-bit intermediates, CPU effect/transition kernels |
| G8 | evidence-matching/equal-division alignment code, Python tool from product path |
| G9 | custom `ort_sys.rs` FFI; possibly SDF refine/tracker |
| G10 | one presentation path; possibly preview cache and parts of custom scheduler |

---

## H. Risk and compatibility analysis

| Risk | Where it bites | Likelihood | Mitigation |
|---|---|---|---|
| **Silent quality regression from deletions** | Tier-1 removals | medium | Parity/golden harness per node; deletions only after harness passes; no deletion of `[UNV]`-blocked items |
| **Colour look changes existing projects** | G7 (linear grade / OCIO) | high | Define compatibility policy: explicit legacy-look mode or versioned grade semantics; golden frames for saved projects; identity grade must be bit-exact |
| **GStreamer codec/plugin coverage gaps** | G5 | medium | Keep FFmpeg fallback path for unsupported codecs (explicit, logged); parity harness includes long-GOP, VFR, random seek, 10-bit |
| **GStreamer plugin licensing** | Packaging (LGPL core vs GPL plugins) | medium | Audit bundled plugin set before making GStreamer authoritative; keep plugin manifest in packaging |
| **Determinism differences between decode paths** | G5 | medium | Frame-identity + PTS + colour-normalised pixel tolerance; no "infinite PSNR between different converters" requirement |
| **OCIO C++ build/ABI on Windows** | G7 | medium | Spike build with pinned toolchain; verify offline build and licence files; measure binary size |
| **FP16 memory/bandwidth on 8 GB / GTX 1650** | G7 | medium-high | Vertical slice benchmark with RSS/VRAM accounting; fallback policy defined before rollout |
| **GStreamer clock does not meet scrub latency** | G10 | medium | Spike first; keep custom ring/clock if measurements require it; document the measured reason |
| **Git does not fit project semantic history** | G11 (R-09) | medium | Split generic vs semantic first; spike gix behind the generic API; abandon if guarantees lost |
| **SQLite migration corrupts or forks state** | G11 (R-10) | low-medium | Dual-write + recovery tests; keep portable JSON manifest |
| **Captions aligner licence/quality** | G8 | medium | Offline-only models with permissive licences; measure WER/CER + boundary MAE before/after; keep old path behind flag until metrics improve |
| **ONNX Runtime binding swap changes DirectML output** | G9 | low-medium | Tolerance comparison on identical inputs; provider capability checks |
| **Large-scale deletion breaks hidden build deps** | G1 | low | CI `cargo check` all workspaces + `cargo tree` diff; staged commits per crate |
| **Test suite fails once Skia is default in tests** | G2 | high (expected) | Triage failures as defects; tracked skip list only with reason; do not restore `cfg(test)` legacy default |
| **Windows-only paths untested on CI (Linux runners)** | G0+ | medium | Hardware lane on Windows; Linux CI for pure Rust/TS; hardware tests never disguised as deterministic unit tests |
| **Loss of institutional knowledge** | All | medium | Deletion list records what was removed and why; git history + this report are the archive |

### Compatibility constraints to preserve

Windows desktop · Tauri shell · offline-first · no mandatory paid AI APIs · no cloud dependency · 8 GB RAM / GTX 1650 / i5 viability · Rust + TypeScript sustainability. None of the proposed replacements requires a cloud service or paid API; all candidates have offline Windows builds (verify per library at spike time).

---

## I. Quality and performance validation plan

### I.1 Evidence-first rules

1. No numeric acceptance threshold is invented before a measured baseline. The previous audit's numbers (IoU > 0.90, PSNR > 40 dB, WER < 12 %, 1 % mask-area delta, 0.01 px advance, < 3 s startup) are **candidates to calibrate**, not gates.
2. Every node has (a) a harness, (b) a reference output/dataset, (c) a measured before/after table, (d) a decision.
3. Distinguish deterministic CI tests from hardware qualification; run the latter on a real Windows machine with recorded build/commit/GPU.
4. Metrics per domain:
   - Video/colour: PSNR + SSIM + VMAF (encode), ΔE2000 (colour patches), banding count on gradients, frame-identity/PTS checks.
   - Audio: sample peak, true peak (dBTP), integrated LUFS/LRA, null-test residual (dBFS), EBU Tech 3341/3342 vectors for loudness.
   - Text: golden images (glyph shapes, spacing, faux styles, skew, blur), measure-vs-paint advance delta.
   - Captions: WER, CER, word-boundary MAE, alignment-method distribution.
   - Masks: IoU, boundary F-score, temporal flicker via boundary displacement (not raw area delta).
   - Performance: export fps/wall time, seek-to-frame latency, preview dropped frames, A/V sync error, RSS/VRAM on target hardware.
   - Complexity: lines deleted, crate count, workspace members, build time, test count.

### I.2 Harness inventory (build in Wave 0/1, before refactors)

| Harness | Purpose | Feeds |
|---|---|---|
| CI test/build/lint (Rust workspaces, TS typecheck/test) | Regression gate | all nodes |
| Skia text suite (`NER_TEXT_BACKEND=skia`) + golden fixtures | Text parity | G2 |
| Preview/export frame parity (paused frame vs exported frame) | Catch divergence | G5, G7, G10 |
| Decode parity (frame identity, PTS, seek, VFR, 10-bit) | GStreamer vs FFmpeg | G5 |
| Audio live/offline null test + loudness/true-peak report | Audio parity | G6 |
| Colour patch ΔE + gradient banding | Colour correctness | G7 |
| Caption WER/boundary MAE | Alignment quality | G8 |
| Mask IoU/flicker | Segmentation quality | G9 |
| Release-build playback qualification (same hardware, recorded commit) | Runtime baseline | G10 |
| Manifest ↔ dispatch ↔ preflight parity test | Registry integrity | G4 |
| Deletion audit (cargo tree, build time, test status) | Prove deletions safe | G1 |

### I.3 Exit criteria per node (measurable)

- **G0:** CI fails on a deliberately broken Rust test and a broken TS typecheck; existing suites recorded.
- **G1:** `cargo check --workspace` green for engine, export, shell; TS typecheck/test green; `cargo tree` shows transit/craft-* gone; app launches (manual smoke) with audio-lab WAV path verified.
- **G2:** all golden fixtures pass under Skia; main text suite runs Skia in CI; legacy deleted.
- **G3:** command corpus parity between Rust and UI; TS reducer deleted; no user-visible regression in smoke test.
- **G4:** manifest parity test passes; duplicated lists deleted; adding a kind requires touching one file.
- **G5:** frame identity + PTS + seek parity on fixtures; export throughput recorded before/after; FFmpeg per-frame path deleted.
- **G6:** null-test residual ≤ target measured threshold (e.g., < −60 dBFS, calibrated); every export reports LUFS/true-peak; limiter opt-in verified.
- **G7:** identity grade bit-exact; ΔE on reference patches within calibrated tolerance; banding test improved vs baseline; RSS/VRAM on target hardware within budget; u8 grading path deleted.
- **G8:** WER/CER and boundary MAE baseline published; aligner improves boundary MAE without WER regression; heuristics deleted.
- **G9:** `ort` output parity within tolerance; metric baseline published; FFI deleted.
- **G10:** GStreamer-clock spike vs release qualification numbers; one presentation path chosen; loser deleted.
- **G11:** each spike ends in a written decision (adopt/reject) with measured evidence; no open-ended "investigate" without an owner/date.

---

## J. Prioritised architectural restructuring roadmap

### Phase 0 — Trustworthy baseline (no product change)

- R-17: add CI gates (engine/export/tauri tests, editor-ui typecheck/test, clippy), split hardware lane.
- Record baseline: `838c75a0f`, toolchain, hardware, release-build playback qualification (the historical numbers are debug exe + 320×240 fixture).
- Correct the audit's factual errors in the record: transition counts (48/121/85/133), Next.js `^16.0.7`, `audio_session.rs` 10,802 lines, CI already runs two narrow Rust tests.
- Deliverable: green CI on unchanged code.

### Phase 1 — Dead-weight removal (largest deletion, zero behaviour change)

- R-18: delete Transit vendor except cpal fork; remove 2 unused shell deps.
- R-01 partial: replace WAV call site; delete `craft-audio`, `craft-media`, `craft-xml`, `craft-docpath`.
- R-17: delete empty stub crates/dirs; move `verify/` artifacts out of git; delete unused `curves-wasm` or wire it.
- R-14: decide connector keep/delete.
- Deliverable: ≈ 478k lines removed, build time and crate count reduced, all tests green.

### Phase 2 — Single-owner consolidations (no new frameworks)

- R-03: text parity on Skia, delete legacy painter.
- R-12: Rust single state authority, delete TS reducer twin.
- R-06: one effects/transitions manifest → codegen, delete duplicate lists.
- R-05 (prep): make GPU authoritative, retire CPU kernels where GPU parity exists.
- Deliverable: one implementation per responsibility for text/state/effects; measurable code reduction.

### Phase 3 — Media pipeline and audio consolidation

- R-01: GStreamer export provider parity → default → delete per-frame FFmpeg decode.
- R-02: `MixPlan` + one DSP stack; delete `soundcraft-dsp` duplicate / decompose `audio_session.rs`; wire loudness/true-peak measurement; optional limiter.
- R-15: add proxy generation via GStreamer/FFmpeg.
- Deliverable: one media pipeline, one audio graph, delivery measurement on every export.

### Phase 4 — Colour and precision programme

- Write canonical frame contract.
- Vertical slice: 10-bit/HDR decode → OCIO input transform → linear float grade → composite → OCIO output → encode → compare; benchmark on GTX 1650/8 GB.
- Migrate GPU intermediates to FP16, CPU frame to f32; delete u8 grading path and duplicate shader.
- Deliverable: metadata-aware, linear-light, float pipeline with measured ΔE/banding/RSS.

### Phase 5 — Captions, masking, playback spikes

- R-07: caption metric harness → forced aligner → delete heuristics.
- R-08: `ort` crate swap → mask metric harness → evaluate OpenCV/refinement.
- R-11: GStreamer clock/playback spike → one presentation path; preview-cache decision.
- Deliverable: measured quality baselines; fewer custom inference/timing layers.

### Phase 6 — Storage/history/interchange investigations

- R-09: VCS split + gix spike.
- R-10: SQLite autosave/recovery spike.
- R-14: OTIO round-trip spike.
- R-04/R-06: OpenFX host feasibility (only after internal effect model is stable).
- Deliverable: adopt/reject decision per spike with evidence.

### Phase 7 — Long-term refinement

- Repository hygiene, accessibility pass, memory/stress testing, packaging validation, long-session stability.
- Only after the above: evaluate remaining "RETAIN" items for competitive necessity.

### Governance rule (from the brief, enforced)

> **Every technology adoption must have a corresponding technology-removal decision.** No PR adds a dependency without naming the code it deletes or retires.

### Sequencing summary

| Phase | Nodes | Deletion/replacement scale | Behaviour change |
|---|---|---|---|
| 0 | CI/baseline | none | none |
| 1 | D-01…D-10 | ≈ 478k lines | none |
| 2 | R-03, R-12, R-06, R-05 prep | large (legacy painter, TS twin, duplicate lists, CPU kernels) | visible only via fixed defects |
| 3 | R-01, R-02, R-15 | medium-large | performance/audio delivery improvements (measured) |
| 4 | R-04, R-05 | medium | colour/precision improvement (measured, compatibility policy) |
| 5 | R-07, R-08, R-11 | medium | quality/accuracy improvements (measured) |
| 6 | R-09, R-10, R-14 | uncertain (spike-gated) | none until adopted |
| 7 | hygiene | small | none |
