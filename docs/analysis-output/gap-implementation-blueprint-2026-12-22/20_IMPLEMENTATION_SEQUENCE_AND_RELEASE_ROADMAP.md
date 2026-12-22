# 20 · IMPLEMENTATION SEQUENCE AND RELEASE ROADMAP

Execution waves with entry and exit gates. A wave starts only when its entry gate is PASS.

## Wave 0 - Measurement and safety net

| Item | Owner | Entry | Exit gate |
|---|---|---|---|
| Benchmark harness (startup, playback FPS, scrub, export throughput, RAM/GPU) | PERF-01 | release-capable Windows host | reproducible numbers recorded for 5 runs, cold/warm |
| Render parity harness (golden corpus, adapter-required) | RENDER-03 | none | per-kind coverage report; suite fails without adapter |
| UI tests in CI | UI-01 | none | workflow runs all frontend test files |
| Runtime qualification smoke | QUAL-01 | suitable host | app launches, imports, plays, exports |

**Exit:** all four items pass or are explicitly BLOCKED with environment evidence.

## Wave 1 - Correctness foundation (existing programme)

Entry: Wave 0 harness.
Workstreams: CMD-01→02, TIME-01, HIST-01, RENDER-01→04, COLOR-01, EXPORT-01, LIFE-01→03,
AUDIO-01→02, MEDIA-01→02, UI-01, AGENT-01, KEYFRAME-01.
Exit: every workstream's acceptance criteria pass on the harness; cross-dissolve resolved or
preserved as an explicit open failure; Wave 1 declared complete by its owner.

**Current state (handoff, 2026-12-22): NOT ESTABLISHED.** Shared-file ownership is not
released; CMD-01/02, TIME-01, HIST-01, KEYFRAME-01 are not accepted.

## Wave 2 - Integration-first capabilities (low architectural risk)

| Gap | Start condition | Deliverable | Release gate |
|---|---|---|---|
| GAP-03 Proxy | MEDIA-01/02 stable; decoder selection contract | proxy generate/activate/relink/decode; export-original policy | proxy never used as export source without explicit choice; cache keys change with proxy state |
| GAP-11 Smart bins | MEDIA-01; metadata units typed | normalized metadata index + saved queries | query results match a manual filter fixture |
| GAP-10 Delivery queue | EXPORT-01 | persistent queue, retry, presets, upload adapters | queued job survives restart; validation mandatory |
| GAP-02 Text-based editing | CMD-01; TIME-01; captions provenance | transcript→edit compiler + reconciliation | text edit equals equivalent manual edit in both reducers |

## Wave 3 - Contract-changing capabilities

| Gap | Start condition | Deliverable | Release gate |
|---|---|---|---|
| GAP-04 HDR | COLOR-01 (one PQ convention); RENDER-03; EXPORT-01 | full SDR/HDR contract through encoder/muxer/preflight | decoded output metadata + measured luminance round-trip |
| GAP-06 AI audio | AUDIO-01; inference runtime; model policy PD-09 | denoise/dereverb/isolation/separation/diarization + preview + stem export | objective A/B + blind subjective panel |
| GAP-01 Multicam | TIME-01; CMD-01; UI-01 | multicam group model, sync, angle switching, flattening | 3-angle waveform sync + angle cuts undoable |

## Wave 4 - Architecture and ecosystem

| Gap | Start condition | Deliverable | Release gate |
|---|---|---|---|
| GAP-05 Node compositing | RENDER-01→04; CMD-01 | persistent user graph compiled to the existing render plan | saved graph renders identically to timeline equivalent |
| GAP-09 Plugin SDK | CMD-01 stable; PD-07 | versioned manifest/API/sandbox | example plugin under limits, errors isolated |
| GAP-08 Collaboration | PD-01, PD-03; LIFE contracts | sync service + presence + merge | two clients merge without loss (test env) |
| GAP-07 Immersive | AUDIO-01; GAP-06 | buses/objects/panning/monitoring/ADM | stereo/multichannel parity first, then object test |
| GAP-12 Control surfaces | UI-01; PD-05 scope | MIDI/HID layer + Mackie adapter | fader/transport round-trip with feedback |
| GAP-13 Cross-platform | PD-04 | platform trait boundaries | Windows unchanged; second platform boots |

## Parallelisation

- Waves 2 and 3 can overlap only across distinct file ownership (see doc 18).
- GAP-08/09/12/13 remain design-only until their product decisions.
- No gap starts before Wave 1's shared contracts are released.

## Release gates (cumulative)

1. **Gate R0**: harness exists; no feature claims without it.
2. **Gate R1**: foundation accepted (Wave 1 complete) - render parity, export trust, persistence trust.
3. **Gate R2**: integration-first capabilities delivered and validated.
4. **Gate R3**: HDR/AI audio qualified on real media.
5. **Gate R4**: professional workflow release (multicam, compositing, SDK, collaboration as scoped).

## What must complete first

- Render parity before HDR, node compositing, AI audio quality claims.
- Audio parity before AI audio and immersive.
- Media registry/GC before proxy and delivery.
- Command semantics before text-based editing, compositing persistence, plugin API.
- Ownership handoff before any shared-file work.

## Risk-adjusted recommendation

The first real professional milestone is not a feature but a proof: one representative
project from import to final export where every edit, effect, transition, caption, mask,
colour adjustment and audio operation survives the pipeline and is validated by decoded
output. Wave 0 + Wave 1 deliver exactly that proof.
