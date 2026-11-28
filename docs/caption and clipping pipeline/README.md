# Caption & Clipping Pipeline — complete technical report

**Date:** 2026-11-27
**Scope:** the two subsystems recently attached to Octavius Studio — the offline caption engine (`octavius-captions`) and the short-video clipping pipeline (`octavius-clipping`) — compared with their parent repositories `power-word-detection/` and `Trimora_v2/`, including the Tauri bridge, the React editor UI, tests, benchmarks, and the minimal frontend you described.

**How this report was produced**
1. Read-only source inspection of both Rust crates, both parent Python repos, the Tauri commands, the TypeScript bridge/UI, and the existing port specs/audits.
2. Three independent fresh-context audits (caption parity, clipping parity, end-to-end UX/wiring).
3. Actual execution of the Rust test suites, the two frontend contract tests, and the bridge-wiring gate.
4. New reproducible benchmark harnesses (debug + release) — source included in `05_BENCHMARK.md`.

Claims from the repository's own documents are treated as **claims to verify**, not facts. Where a document contradicts the source, the source wins and the contradiction is recorded.

---

## 1. Executive verdict — in plain language

> Think of the system as three layers: **(A) the brain** (Rust code that does the work), **(B) the cable** (Tauri commands + TypeScript client), and **(C) the window** (the React UI you see).

| Question | Short answer |
|---|---|
| Are the two Rust engines real, or stubs? | **Real and substantial.** They are careful re-implementations of the parent repos' deterministic logic, with typed data, fail-closed validation, and a large test suite. |
| Are they identical to the parents? | **No.** The clip-selection mechanics are high-fidelity; the "AI intelligence" (LLM summaries, embedding clusters, story semantics, V10.1 objectives) is replaced by deterministic heuristics whose outputs are mostly discarded. For captions, LLM refinement and acoustic word alignment are replaced by identity/no-op equivalents, which makes several quality stages inert. |
| Does caption generation work fully offline? | **Inference: yes.** Whisper.cpp runs locally from an installed GGUF; no network call exists in inference. The only network code is an explicit, user-triggered model download. |
| Does clipping work fully offline? | **Yes, with local preconditions:** an installed Whisper GGUF and ffmpeg. No HTTP/API key/webhook/Python. |
| Is anything broken? | **Yes — one critical wiring bug and several real bugs.** The most important: captions install models into `<app-data>/models`, but clipping looks in `<app-data>/clipping/models`, so clipping jobs fail closed unless a model is manually copied. Also, a caption success path never records its duration or writes its log, and an untrusted `role: "llm"` can panic the caption import command. |
| Is the pipeline fully tested end-to-end? | **No.** 199 Rust tests + 8 frontend contract tests pass, but they are mostly unit/static tests. No real-speech E2E was possible: **no `.gguf` model is installed on this machine**. Only the ffmpeg render leg has a real-media test. |
| Is the requested minimal frontend present? | **Partially for clipping, absent for captions.** Clipping has a per-clip dialog with a gallery of up to 20 playable candidate videos, selection, import, delete, and progress — but no persistent dock, no minimize/maximize, no per-item reject, and progress is lost when the dialog closes. Captions have **no results screen at all**: generation immediately auto-commits caption clips to the subtitle track. |
| Can we expect 15–20 clips? | **Up to 20, never guaranteed 15.** `PREVIEW_TOP_K = 20`; gates (score ≥ 0.35, duration 15–90 s, ≤30 s gaps) legitimately return fewer, or none. |
| Is the UX "everything stays until the user rejects"? | **Not yet.** Clipping results persist in app-data until explicit whole-set delete (and deletion is blocked once imported clips reference the MP4s); captions do not persist as results at all. |

### The single most important thing to fix first
The model-directory mismatch: `clipping_worker.rs:60` calls `EngineBundle::installed(Profile::Lite, &root.join("models"), lang)` where `root` is `<app-data>/clipping`, while caption model setup installs to `<app-data>/models` (`captions.rs:34-36`, `models/manager.rs:65-71`). **Fix this before attempting any manual E2E test.**

---

## 2. Verified numbers

| Metric | Result |
|---|---|
| Rust tests (`octavius-captions` + `octavius-clipping`) | **199 passed, 0 failed, 0 ignored** (142 + 10 + 9 + 25 + 5 + 1 + 7; doc-tests 0). Re-run exit code `0`. |
| Frontend static contract tests (captions + clipping) | **8 passed, 0 failed** (`node --import tsx --test`). |
| Bridge-wiring gate | **FAIL — 56 problems, all pre-existing** (audio/matte/export/scopes/etc.). **None** caption- or clipping-related. |
| Real speech E2E | **Not run** — no GGUF model found in `APPDATA`, `LOCALAPPDATA`, or the repo. |
| Real ffmpeg render leg | **PASS** — 1 test produced a real MP4 and verified it with ffprobe (2.87 s, 3 ranges). |
| Clipping analysis, 48 sentences / 600 s, release, n=7 | p50 **2.391 ms**, p95 **3.088 ms**, 20 candidates. |
| Caption analysis, 120 s audio, release, n=7 | p50 **81.225 ms**, p95 **98.107 ms** (synthetic transcript, no whisper). |
| Environment | Intel i5-10300H, 4C/8T, 7.84 GB RAM, Windows 11, Defender real-time protection **ON**, ffmpeg 8.1.2, rustc/cargo 1.97.1, debug + release measured separately. |

---

## 3. Status legend used throughout this report

`Implemented · Unit-tested · Contract-tested · Integration-tested · E2E-tested · Independently audited · Deferred · Not implemented`

A green unit suite is **not** evidence of production integration. Every status in this report names what was actually exercised.

---

## 4. Reading guide

| File | What it answers |
|---|---|
| [`01_ARCHITECTURE_AND_DATA_FLOW.md`](01_ARCHITECTURE_AND_DATA_FLOW.md) | Where the code lives, what each stage does, what data flows between stages, how a result reaches the timeline. Written for someone who knows nothing about the internals. |
| [`02_PARITY_AND_MISSING_LOGIC.md`](02_PARITY_AND_MISSING_LOGIC.md) | Feature-by-feature comparison with `power-word-detection/` and `Trimora_v2/`. What was preserved, replaced, discarded, or never wired. |
| [`03_FRONTEND_UX_AND_MINIMAL_PANEL.md`](03_FRONTEND_UX_AND_MINIMAL_PANEL.md) | The exact current user experience, a full UI inventory, the gap against your requested results screen, and a concrete design for the minimum panel (progress, gallery, select/reject, minimize/maximize, timeline hand-off). |
| [`04_TESTING_AND_VERIFICATION.md`](04_TESTING_AND_VERIFICATION.md) | Every command run, verbatim results, and — importantly — what each test does **not** cover. |
| [`05_BENCHMARK.md`](05_BENCHMARK.md) | Method, raw distributions, debug vs release, what is excluded (whisper/ffmpeg), and how to reproduce. |
| [`06_FINDINGS_RISKS_AND_NEXT_STEPS.md`](06_FINDINGS_RISKS_AND_NEXT_STEPS.md) | Prioritized findings with severity, evidence, user-visible impact, and recommended fixes. |
| [`07_GLOSSARY_FOR_BEGINNERS.md`](07_GLOSSARY_FOR_BEGINNERS.md) | Plain-language explanations of ASR, alignment, power words, embeddings, ranking, MMR, Tauri, DTO, publication gate, and the rest. |
| [`08_PHASE1_REMEDIATION.md`](08_PHASE1_REMEDIATION.md) | What Phase 1 actually changed, the exact verification evidence, and what remains. |
| [`09_PHASE2_CAPTION_ACCURACY.md`](09_PHASE2_CAPTION_ACCURACY.md) | whisper.cpp capability investigation, genuine word timing, provenance contracts, the evidence-based quality validator, and honest accuracy limitations. |
| [`10_WORKSPACE_RECOVERY_AND_PHASE3_AUDIT.md`](10_WORKSPACE_RECOVERY_AND_PHASE3_AUDIT.md) | Workspace reset investigation, recovery from `work/captions-clipping`, fresh verification, and the Phase 3 audit-only findings (no ranking changes yet). |
| [`11_PHASE3_SLICE1_RANKING_EVIDENCE.md`](11_PHASE3_SLICE1_RANKING_EVIDENCE.md) | Phase 3 Slice 1: typed ranking evidence preserved from `rank()` through `ClipSet`, DTO, bridge and UI, with full verification evidence. |
| [`12_PHASE3_SLICE2_ELIMINATION_REASONS.md`](12_PHASE3_SLICE2_ELIMINATION_REASONS.md) | Phase 3 Slice 2: typed, evidence-bearing elimination reasons at every rejection gate, carried through DTO and bridge; coverage, compatibility and unclassified paths. |
| [`13_PHASE3_SLICE3_SOURCE_RANGE_ENFORCEMENT.md`](13_PHASE3_SLICE3_SOURCE_RANGE_ENFORCEMENT.md) | Phase 3 Slice 3: one source-range invariant enforced at generation, engine acceptance, shell and import by extending Phase 1 primitives; audit, boundary tests and verification. |
| [`14_PHASE3_SLICE4_DURATION_DOMAIN.md`](14_PHASE3_SLICE4_DURATION_DOMAIN.md) | Phase 3 Slice 4: duration-domain audit and correction (source span vs rendered clip) across generation, ranking, evidence and bridge. |
| [`15_PHASE3_SLICE5_MMR_AND_BOUNDARIES.md`](15_PHASE3_SLICE5_MMR_AND_BOUNDARIES.md) | Phase 3 Slice 5: MMR audit and boundary verification under corrected duration semantics, legacy-evidence default assessment. Final approved slice. |
| [`16_PHASE3_CLOSURE_REVIEW.md`](16_PHASE3_CLOSURE_REVIEW.md) | Phase 3 closure: consolidated final contracts, verification evidence, architectural findings to preserve, outstanding limitations and the scope decision required for any further work. |

---

## 5. One-paragraph mental model

The caption engine takes a 16 kHz mono WAV, measures audio quality, splits it into overlapping chunks, transcribes each chunk locally with Whisper.cpp (or accepts a supplied transcript), cleans and splits the text into timed sentences, interpolates word times evenly, marks "power words" for bold styling, and returns typed caption layers — no SRT/VTT, no server. The clipping engine takes those timed sentences, splits them into atomic hook/body/ending segments, computes text features, builds hook×body×ending candidate triples, scores and ranks them with six signals, caps the list at 20, and returns candidate metadata; the Tauri shell then renders each candidate's three source ranges into an MP4 with ffmpeg and persists the set in app-data. The React editor triggers both from the timeline, shows progress, and places accepted results on the timeline — but only clipping has a results gallery, and neither has the persistent, minimizable results screen you described.

---

## 6. Honest limitations of this report

- No model installed → no real speech → no measured WER/timestamp accuracy and no true UI→ASR→timeline E2E. Any quality claim about real speech is **not** made here.
- The audits were read-only static inspections plus the test runs described above; they did not run the packaged desktop app.
- Benchmarks measure deterministic analysis only, on synthetic inputs. Real-world cost is dominated by Whisper transcription and ffmpeg rendering, which are not included in the micro-benchmarks.
- Existing project documents contain contradictions (notably stale caption implementation-report claims about model hashes and "no ffmpeg"). This report flags them rather than silently choosing one.
