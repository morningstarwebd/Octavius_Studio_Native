# 19 · TEST AND ACCEPTANCE MASTER MATRIX

- **Date:** 2026-12-22 · **HEAD:** `0402ce46d` (verified this session with `git rev-parse`; the working tree has uncommitted modifications, so anchors are HEAD+worktree as the blueprints record them).
- **Method:** AGGREGATED, NOT EXECUTED. This document reads the E8 test/acceptance sections of the 13 gap blueprints (`03_GAP_01` … `15_GAP_13`) and the foundation plan documents `03_DETAILED_IMPLEMENTATION_PLAN.md` + `06_TEST_STRATEGY_AND_RELEASE_GATES.md` (folder `analysis-output/final-professional-architecture-plan-2026-12-22/`). No build, no test, no benchmark and no runtime was executed. Nothing below is a measured result.
- **State vocabulary (as in the blueprints):** PROPOSED · NOT TESTED · BLOCKED · PLANNED · REPORTED · EXECUTED. All E8 items in the 13 gap blueprints are PROPOSED and NOT TESTED.
- **Counting rule:** one numbered E8 item or one acceptance bullet = one acceptance item. Section-level gate bullets that restate a test group are included as written in each blueprint and counted once. Per-gap counts are in the table; the total is the sum.
- **Do not invent numbers:** every threshold below is quoted from a blueprint, or is explicitly marked `PROPOSED` as a replacement in §4.

---

## 1 · MASTER ACCEPTANCE TABLE (GAP-01 … GAP-13)

Column cells give item counts and section references; `–` = the blueprint defines nothing in that column. Every row is NOT TESTED.

| ID | Capability | Unit tests | Parity (Rust/TS) | Integration | Persistence | Runtime / E2E | Performance benchmarks | Golden media fixtures | Output validation | Negative controls | Regression suite | Numerical acceptance criteria (exact) | Blocked items | Total |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| GAP-01 | Multicam editing | 12 (#1-6, sync #15-20) | 3 (#7-9) | 5 (#10-14) | 2 (#13-14) | 3 (#21-23) | 3 (#21-23) | 2 (#24-25) | A1 A2 A5 A7 | 3 (#16, #17, A3) | A6, A8, #6 legacy round-trip | lag ±10 ms; confidence ≥ 0.8 identical / < 0.5 negative; A4 ≥ 95 of 100 fixtures within one 10 ms bucket; < 15 s; < 150 MB; < 400 MB; < 50 ms | #21-23; A8; real-media E2E | 33 |
| GAP-02 | Text-based editing | 9 (#1-9) | 3 (#10-12) | 6 (#13-18) | 4 (#19-22) | 3 (#23-25) | 3 (#23-25) | 4 (#26) | A1-A6, A8 | 4 (#27-30) | A2, A4, A5 | ±1 frame + ≤ 80 ms guard; round-trip 1e-6; caption map 1 ms; lock hold < 100 ms; extra memory < 50 MB; undo ≥ 25 (or ≥ 100); RSS ≤ model + 500/900 MB; 100/100 randomized intents | #23-25 (8 GB target); 1-hour generation | 38 |
| GAP-03 | Proxy workflow | 5 (#1-5) | – | 6 (#6-11) | 1 (#4 round-trip) | 3 (#12-14, opt-in FFmpeg) | cancel interval (undefined) | – | 0 export frames from a proxy; diagnostic line; original fallback; bake cache never mixes | 1 (#9 injected proxy guard) | #7 must fail before path-equality fix; #10 GC | zero proxy frames in export; cancellation within "one FFmpeg progress interval" (undefined) | #12-14; hardware playback | 19 |
| GAP-04 | HDR delivery | 7 (unit #1-7) | 1 (cross-module PQ, unit #1) | 5 (#8-12) | – | 4 (#13-16, opt-in) | – | PQ chart 0/100/203/1000/4000 nits | ffprobe tags vs measured signal; nits patches | 1 (#5: H.264 8-bit, 12-bit, DV, HDR10+) | #16 MSE < 10; #12 no sequence mutation | ±2 % or ±1 code value; 1 LSB / ΔE ≤ 1; 203-nit white; SDR tone-map peak < 100 nits; MSE < 10 | #13-16; HDR-07 FFmpeg flags; HDR display | 27 |
| GAP-05 | Node compositing | 10 (#1-10) | – | 8 (#11-18) | 2 (#11, #13) | – | 2 (#19-20) | #15 byte-identical frames; gate fixture | #15 timeline equivalence; #16 forensic dump | 7 (#3-7, #12, #17) | Gate: no golden changes for projects without graphs | compile ≤ 1 ms / 32 nodes; pool ≤ 64 MB; node 33 rejected | #19-20; GPU #15 | 25 |
| GAP-06 | AI audio | 8 (E8.1 rows) | – | 4 (E8.2) | provenance in baked asset | A/B evaluation plan | xRT ≥ 1× GTX 1650 preview; 1 GB RSS cap; no allocation in callback | A/B corpus + hidden reference | objective metric table (SI-SDR, PESQ, STOI, WER, DER, …) | no classical fallback; null test; corrupt download | thread-discipline guard; WER non-regression | −120 dBFS chunker; resampler threshold (vague); PESQ margin (vague); MUSHRA ≥ 5 | ORT/models absent; GPU; listening panel | 13 |
| GAP-07 | Immersive audio | 5 (#7-11 layout) | 6 (#1-6) | 7 (device #12-14, export #15-18) | 2 (#15, #17 WAV mask) | – | 3 (#19-21) | WAV/ADM fixtures #15-18 | #15 mask, #16 container count, #18 ADM parse | 2 (#10 unknown mask, #18 malformed axml) | #12 today's 6-ch placement anchor; Phase A stereo regression | ≤ 1e-6 per sample; −3 dB fold; < 100 MB over baseline; faster than real time | #19-21; real 7.1.4 device; ADM fixture nonexistent | 25 |
| GAP-08 | Collaboration | 2 (T3, T6) | – | 5 (T1, T2, T5, T7, T8) | 2 (T3 receipt, T2 checkpoint) | 1 (T4 crash) | 2 (T9, T10) | – | T1 identical canonical hash | 3 (T6, T7, T8) | – | 100 replays: one receipt, hash unchanged; T9/T10 budgets undefined (U6) | No server exists; T9/T10 budgets | 10 |
| GAP-09 | Plugin & scripting | 7 (contract) | 1 (envelope golden TS/Rust) | 7 (isolation) | manifest registry / install | 3 (E2E) | memory cap, timeout, concurrency | envelope v1 JSON | project changes only through receipts | permission deny; path escape; IPC fuzz; no-GPU | registry-stability test | host 1.4 accepts min 1.0/max 1.9, rejects min 2.0 | All execution (EN-01/EN-04) | 18 |
| GAP-10 | Delivery & DCP | 4 (T3, T4, T9, T13) | – | 8 (T1, T2, T5-T8, T10, T11) | 2 (T1, T13 queue journal) | 1 (T6 watch folder) | 2 (T12, T14) | 1-second DCP composition (T8) | T8 CPL/PKL/ASSETMAP + hashes; T10 J2K; T11 5.1 | 1 (T9) | T1 artifact hashes unchanged | CPL duration = MXF frame count; bitrate cap; disk preflight | External DCP validator; upload targets | 14 |
| GAP-11 | Smart bins | 1 (#3 query matrix) | 1 (#2) | 4 (#4-7) | 2 (#1, #10) | 1 (#12 UI) | 1 (#9 → E6) | – | #5 index equivalence; #11 probe_ok | 3 (#3 None predicates, #8 no-hash, #11) | #7 folder independence | 500-command property; 1 ms upsert; 150 ms rebuild; 16 ms query; 2 KB/asset | #12 UI; #9 benchmark | 12 |
| GAP-12 | Control surface | 6 (#1, #2, #4-6, #8) | – | 2 (#3, #7) | app-level binding | 1 (#10 hardware) | 1 (#9 p95 ≤ 10 ms) | captured device traces (blocked) | #5 feedback diff; #6 echo suppression | 2 (#7 unplug, #8 fuzz) | – | p95 ≤ 10 ms; 14-bit endpoints exact, round-trip ±1 LSB; 100,000 fuzz sequences | #10 hardware; #1 traces | 10 |
| GAP-13 | Cross-platform | 2 (#5 path lint, #6 grep) | 1 (#2 cargo tree target) | 2 (#3 traits, #7 stub) | – | 2 (#1 gate, #4 Windows regression) | 1 (#8 within 2 % baseline) | – | #10 signing | 1 (#6 ungated Windows imports) | #1, #4 | startup and preview p95 within 2 % of recorded baseline | #2 non-Windows CI; #9 packaging; #10 signing | 10 |

**Totals:** 33 + 38 + 19 + 27 + 25 + 13 + 25 + 10 + 18 + 14 + 12 + 10 + 10 = **254 acceptance items**.

Cross-check the GAP-01 sync confidence values: test #16 says `confidence < 0.5 (or None)` while A4 says "never exceed 0.5" for negative controls; the strict reading (< 0.5) is the one a test can assert.

---

## 2 · FOUNDATION WORKSTREAM ACCEPTANCE (from 03_DETAILED_IMPLEMENTATION_PLAN.md / 06_TEST_STRATEGY_AND_RELEASE_GATES.md)

State: none is accepted as of the 2026-12-22 handoff; Wave 1 is "NOT ESTABLISHED" (`20_IMPLEMENTATION_SEQUENCE_AND_RELEASE_ROADMAP.md`).

| Workstream | Objective | Acceptance evidence from the plan | Release gate (06) |
|---|---|---|---|
| CMD-01 | Canonical command semantics | split → mapping → select → move → delete → undo → redo → save → hydrate passes; completion: parity replay 144/144 or more, zero diffs + reduction tests | G-EDIT (all pass, identity stable); G-PARITY (≥ 144 ops, 0 diffs) |
| CMD-02 | Identity and receipts | split → subsequent command on the mapped id; repeated idempotency key → same response, no duplicate edit | G-EDIT receipt log |
| TIME-01 | Typed time domains, canonical mapping | 8 rates, reverse, speed, VFR, split/trim, round-trip, preview/export agreement | G-TIME: 0 diffs (core tests + TS golden) |
| HIST-01 | Deliberate undo model | every mutating command apply → undo = before → redo = after; memory eviction | via G-EDIT |
| MEDIA-01 | One media registry | import → reference → save → reopen; shared blob; remove one reference; last reference; lease vs GC; crash during reclaim; missing source; relink | G-MEDIA |
| MEDIA-02 | Lease and GC protocol | concurrent readers + GC + import; simulated crash states (Live → Reclaiming → Gone) | G-MEDIA: no leaked or wrongly collected blob |
| LIFE-01 | Lifecycle state machine | every transition valid, no data loss on the lifecycle fixture; reopen round-trip | G-LIFE: state trace |
| LIFE-02 | Save, revisions, dirty state | edit during save; interrupted save; hydration not dirty | via G-LIFE |
| LIFE-03 | Recovery contract | the 12 recovery scenarios in 05 | via G-LIFE / Workflow E |
| RENDER-01 | Shared evaluation and render plan | snapshot → evaluation → canonical plan consumed by preview and export (Workflow D) | G-RENDER |
| RENDER-02 | Capability schema | executor tuple comparison + overstatement meta-test | G-RENDER |
| RENDER-03 | CPU/GPU oracle | golden corpus across transitions, blend, alpha, opacity, merged, masks, text, keyframes, effects, rates, colour; tolerance per pixel format measured, never loosened to pass | G-RENDER: all fixtures within documented tolerance |
| RENDER-04 | Cross-dissolve investigation | mean residual 17.539 vs asserted two-layer law < 2.0; fix the violating side, or preserve as explicit open failure | G-RENDER / Wave 1 exit |
| COLOR-01 | Colour pipeline | typed `ColorContext` at every boundary; SDR correctness first, HDR separately gated; `check_numerics.py` 54/54 EXECUTED | G-RENDER |
| EXPORT-01 | Delivery correctness | representative multi-clip timeline fixture (split, transition, mask, animated text, effects, audio automation, speed) + mandatory decoded-content validation | G-EXPORT: video/audio/metadata match |
| AUDIO-01 | Shared audio primitives | one processing order and parameter semantics; state survives block boundaries; seek policy; explicit layout; real-time-safe callback | G-AUDIO: equivalent signal within tolerance |
| AUDIO-02 | Adoption and limiter justification | replace/justify the 150 ms Lane B settle drain; true-peak ceiling from limiter design and measured output, not fixtures | G-AUDIO |
| UI-01 | Frontend projection and workflows | mirror reconciles receipts (incl. ids); shortcut registry; context menus; drag/drop validates; capability surfaces honest | G-TS: `pnpm test` 0 failures (note: CI currently runs only typecheck, per GAP-02 E1.11) |
| AGENT-01 | Agent parity | UI edit and equivalent agent edit produce identical authoritative state and history (Workflow F) | G-TS / G-EDIT |
| PERF-01 | Measurement-based performance | measure startup reconcile, audio prep, main-thread IPC, base64 readback, export buffering, audio allocations, ONNX placement; only measured wins | Wave 0 benchmark harness |
| QUAL-01 | Live runtime qualification | Workflows A-G on a real host | G-LIVE: session recording — **BLOCKED** (EN-02) |
| QUAL-02 | Installation qualification | clean-VM install/upgrade/uninstall, no data loss | G-RELEASE: installer report — **BLOCKED** (EN-03) |

Additional gates not tied to one workstream: G-SHELL (`cargo test -p octavius-tauri-shell --lib`, 0 failures) and G-TS (`pnpm test`, 0 failures). A gate that cannot run is recorded as BLOCKED, never as a pass.

---

## 3 · RELEASE QUALIFICATION GATES (R0-R4, from 20_IMPLEMENTATION_SEQUENCE_AND_RELEASE_ROADMAP.md)

| Gate | What must pass before the gate |
|---|---|
| **R0** | Wave 0 harness exists: benchmark harness records reproducible numbers for 5 runs cold/warm (PERF-01); render parity harness produces a per-kind coverage report and fails without the adapter (RENDER-03); UI tests run all frontend test files in CI (UI-01); runtime qualification smoke launches, imports, plays, exports (QUAL-01). Exit: all pass **or are explicitly BLOCKED with environment evidence** |
| **R1** | Wave 1 foundation accepted: render parity, export trust, persistence trust. Every workstream §2 passes on the harness (G-EDIT, G-TIME, G-PARITY, G-RENDER, G-EXPORT, G-MEDIA, G-LIFE, G-AUDIO, G-SHELL, G-TS); cross-dissolve resolved or preserved as an explicit open failure; Wave 1 declared complete by its owner |
| **R2** | Integration-first capabilities delivered and validated: GAP-03 proxy (never an export source without explicit choice; cache keys change with proxy state), GAP-11 smart bins (query results match a manual filter fixture), GAP-10 delivery (queued job survives restart; validation mandatory), GAP-02 text editing (text edit equals equivalent manual edit in both reducers) |
| **R3** | HDR / AI audio qualified on real media: GAP-04 (decoded output metadata + measured luminance round-trip), GAP-06 (objective A/B + blind subjective panel) |
| **R4** | Professional workflow release (as scoped): GAP-01 (3-angle waveform sync + undoable angle cuts), GAP-05 (saved graph renders identically to timeline equivalent), GAP-09 (example plugin under limits, errors isolated), GAP-08 (two clients merge without loss), GAP-07 (stereo/multichannel parity, then object test), GAP-12 (fader/transport round-trip with feedback), GAP-13 (Windows unchanged; second platform boots) |

Prerequisites stated by the roadmap: render parity before HDR/compositing/AI-audio quality claims; audio parity before AI audio and immersive; media registry/GC before proxy and delivery; command semantics before text editing, compositing persistence and plugin API; ownership handoff before any shared-file work.

---

## 4 · "NO UNMEASURABLE CRITERIA" CHECK (strict)

16 criteria are not measurable as written. Each replacement is **PROPOSED** here (no blueprint text is changed) and needs owner approval. Everything else in §1 states an exact count, byte equality, a named error, or a numeric threshold.

| ID | Gap · location | Criterion as written | Why not measurable | Proposed measurable replacement (PROPOSED) |
|---|---|---|---|---|
| V-01 | GAP-03 · acceptance bullet 5 | "Generation is cancellable within one FFmpeg progress interval" | The interval is never defined | Cancel acknowledged (job state `Cancelled`) ≤ 500 ms after the flag; temp dir and partial proxy empty within 5 s |
| V-02 | GAP-03 · acceptance bullet 3 | "No black frame on any proxy failure" | No detector or threshold | On missing/corrupt proxy every decoded program frame is non-uniform (luma std-dev > 1.0) and matches the original-path frame at PSNR ≥ 45 dB (or identical hash); diagnostic says `proxy=missing` |
| V-03 | GAP-04 · E2E #15 | "ΔE to a reference SDR render bounded" | No bound | Mean ΔE2000 ≤ 2.0, max ΔE2000 ≤ 5.0 vs reference SDR render; decoded peak ≤ display peak nits |
| V-04 | GAP-04 · acceptance bullet 3 | "SDR exports remain byte-equivalent in behaviour (same tags as today plus explicit Rec.709 tags …)" | "Byte-equivalent" contradicts the added tags; "behaviour" unmeasurable | Decoded baseline diff ≤ 1 LSB per channel (or MSE < 10, the number already cited in #16); tag set = baseline ∪ {explicit Rec.709}; range policy identical |
| V-05 | GAP-06 · E8.1 resampler row | "null residual below a stated threshold" | Threshold not stated | 1 kHz sine, 44.1→48→44.1 kHz: null RMS ≤ −90 dBFS and peak ≤ −80 dBFS |
| V-06 | GAP-06 · E8.2 export parity | "within a stated tolerance" | Tolerance not stated | Max abs sample error ≤ 1e-6 for identical settings; if the neural stage is non-deterministic: per-block SNR ≥ 120 dB and no boundary discontinuity > 1 LSB |
| V-07 | GAP-06 · E8.3 acceptance gate | "beat classical A on median PESQ by a pre-registered margin" | Margin not given | Pre-register median PESQ(B) − PESQ(A) ≥ 0.15 (WB-PESQ); MUSHRA ≥ 5 points (already written); ≥ 3 of 4 noise conditions |
| V-08 | GAP-06 · E8.2 bounded memory | "under a hard RSS cap (e.g. 1 GB)" | "e.g." leaves the cap unfixed | Hard harness-enforced cap = 1 GB RSS for the 30-minute synthetic source; measured peak reported |
| V-09 | GAP-06 · E8.3 measures | "WER … (should not regress)" | No tolerance | WER(B) ≤ WER(A) + 1.0 percentage point absolute, per noise condition |
| V-10 | GAP-07 · E8.1 #5 | "the two resamplers must agree within tolerance or the test documents the chosen single algorithm" | Tolerance unstated; the "or document" branch can swallow a real mismatch | Max abs sample error ≤ 1e-6 at 44.1→48 and 96→48; if one algorithm is chosen, the other path is deleted |
| V-11 | GAP-07 · E8.1 #1 | "max abs error ≤ 1e-6 per sample, or a documented per-stage tolerance with the first divergence reported" | The alternative has no numeric bound | Pre-registered numeric per-stage table (sum/mix ≤ 1e-6; each rack stage an explicit value); first divergence reports stage id + sample index |
| V-12 | GAP-08 · T9 | "project latency unaffected beyond budget" | Budget is U6 (open) | Interim: at 1,000 presence updates/s for 60 s, p95 command latency ≤ 50 ms and p95 project-op latency ≤ 50 ms; presence coalesced to ≤ 10 messages/s per client; U6 ratifies final values |
| V-13 | GAP-08 · T10 | "Merge time recorded (budget TBD …)" | Recording is not a pass/fail | Interim: checkpoint merge on the largest benchmark project ≤ 2 s wall, peak memory recorded; final budget from U6 |
| V-14 | GAP-10 · T14 | "render duration unchanged beyond budget" | No budget | Total wall time ≤ 1.05 × serial baseline; upload bandwidth ≤ configured cap (measured) |
| V-15 | GAP-09 · E8.4 gate | "docs cover every public capability" | "Cover" unmeasurable | Automated check: every `CommandCapability` / SDK method in the registry has a docs anchor and a conformance-kit case; zero uncovered |
| V-16 | GAP-13 · E8 #4 | "preview surface smoke test still presents" | "Presents" undefined | Window created (non-zero HWND), first frame non-black and equal to the recorded Windows baseline hash, preview p95 within 2 % of baseline (#8) |

Borderline items kept as measurable: GAP-10 T12 (space preflight is pass/fail once a fixture size is chosen), GAP-11 #12 (manual UI checklist with concrete steps - automatable but not vague), GAP-01 A6 (no-op-history guard is a boolean), GAP-12 #10 (hardware test is BLOCKED, not vague).

---

## 5 · BLOCKED-EVIDENCE TABLE

Nothing in this table can be verified on the current host. Source: `21_UNRESOLVED_DECISIONS_AND_EVIDENCE_GAPS.md` §3 (EN-xx), `06_TEST_STRATEGY_AND_RELEASE_GATES.md` Level 4, and each blueprint's own BLOCKED markers.

| # | Item | Affected criteria | Exact reason |
|---|---|---|---|
| 1 | All runtime and benchmark numbers | GAP-01 #21-23; GAP-02 #23-25; GAP-05 #19-20; GAP-07 #19-21; GAP-11 #9 | EN-01: no build or runtime was executed on this host |
| 2 | Live WebView2 / Tauri qualification | QUAL-01; G-LIVE; GAP-11 #12; GAP-13 #4 | EN-02: live WebView2 qualification unreliable here (`HWND=0`) |
| 3 | Installation / upgrade / uninstall | QUAL-02; G-RELEASE | EN-03: no VM hypervisor or clean machine; MSI is stale |
| 4 | Shell compilation | GAP-09 runtime; GAP-12 device manager | EN-04: shell build blocked at `whisper-rs-sys` bindgen (libclang); `LIBCLANG_PATH` not set |
| 5 | Full playback suite | GAP-07 device tests | EN-05: 8 GB RAM host; suite cannot run single-process |
| 6 | Competitor benchmark | PERF-01 baselines | EN-06: Premiere Pro / Resolve not installed |
| 7 | GPU parity and GPU performance | GAP-05 #15, #19-20; GAP-06 xRT; GAP-01 #21 | No benchmark run; GPU suites only REPORTED (06 Level 4) |
| 8 | Real audio device / low-latency callback | GAP-07 #12-14, #19 | cpal device path is feature-gated and was never opened (GAP-07 open gap 1) |
| 9 | Control-surface hardware | GAP-12 #10 | No Mackie/MCU-compatible device in this environment |
| 10 | Captured device traces | GAP-12 #1 | Traces absent; exact byte vectors cannot be checked |
| 11 | HDR end-to-end | GAP-04 #13-16; HDR-07 | No HDR-capable run; whether pinned FFmpeg accepts mastering/CLL flags is unverified |
| 12 | Non-Windows compile gate | GAP-13 #2 | No Linux/macOS CI targets exist yet |
| 13 | macOS/Linux packaging and signing | GAP-13 #9-10 | No artifacts, no notarization/signing design |
| 14 | Subjective A/B panel | GAP-06 E8.3 | MUSHRA needs 10-15 screened listeners; not available |
| 15 | ADM/BW64 fixture | GAP-07 #18 | ADM Phase D does not exist yet |
| 16 | External DCP validator | GAP-10 T8-T10 | Validator choice undecided (U13: asdcplib/dcp_inspect vs internal) |
| 17 | Real media fixtures | GAP-03 #12-14; GAP-04 #13-16 | Only limited fixtures exist (06 Level 4: PARTIAL) |
| 18 | 1-hour transcript / large-project runs | GAP-02 #23-25 | Needs a release build on the 8 GB target (EN-01/EN-05) |

---

## 6 · SUMMARY COUNTS

| Metric | Count |
|---|---|
| Gap blueprints aggregated | 13 (GAP-01 … GAP-13), all present |
| Foundation workstreams aggregated | 22 (CMD-01/02, TIME-01, HIST-01, MEDIA-01/02, LIFE-01/02/03, RENDER-01..04, COLOR-01, EXPORT-01, AUDIO-01/02, UI-01, AGENT-01, PERF-01, QUAL-01/02) |
| Acceptance items aggregated (per-gap counts in §1) | **254** |
| Measurable as written | **238** |
| Vague → measurable replacement proposed | **16** (§4, V-01 … V-16) |
| Measurable after replacement (if approved) | 254 of 254 |
| Tests executed in this session | **0** |
| Blocked-evidence rows | **18** (§5) |
| Release gates defined | R0-R4 plus G-EDIT, G-TIME, G-PARITY, G-RENDER, G-EXPORT, G-MEDIA, G-LIFE, G-AUDIO, G-SHELL, G-TS, G-LIVE, G-RELEASE |

*End of document. Read-only aggregation; no repository source, test or config was modified.*
