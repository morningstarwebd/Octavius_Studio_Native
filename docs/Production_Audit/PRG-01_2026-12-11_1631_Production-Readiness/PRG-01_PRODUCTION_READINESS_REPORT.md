# PRG-01 — Production Readiness Gate Assessment (Full Editing Workspace)

| Field | Value |
|---|---|
| Type | Investigation only — no source changes, no test campaigns, no commits |
| Date | 2026-12-11 |
| Report created | 2026-12-11 16:31:15 +05:30 (IST) |
| Evidence base | Master record `MASTER_STATUS_EA-01_to_EA-05.md` (19 addenda), per-item progress reports, targeted current-source spot-checks (F-05, captions, Source Monitor, preroll). No new tests run for PRG-01 |
| Overall verdict | **Not production-ready.** Source-level remediation is extensive and mostly executed-test-backed, but **no complete user workflow (import → edit → play → export) has been demonstrated in the actual application on the current build**. Runtime evidence is the gap, not source defects — with the exceptions itemized in §3 |

## Evidence classifications

- **A — Runtime verified:** demonstrated in the actual application.
- **B — Source and test verified:** implementation + relevant tests support it; runtime proof absent.
- **C — Known limitation:** incomplete, unsupported, or constrained by design/record.
- **D — Unknown:** insufficient evidence for a reliable claim.

Accepted findings were **not** reopened for missing runtime proof; those
gaps are recorded separately in §4.

## 1. Readiness matrix (per area)

### Media ingestion

| Capability | Class | Basis |
|---|---|---|
| Import + probe (adoption machinery) | B | Existed pre-F-09 (F-09 root-cause analysis); probe primitive reused by relink |
| Relink moved/missing media | B | F-09 fixed; tests 7/7 + 21/21 executed; no live-shell relink run |
| Metadata handling | B/D | Probe-derived decode info exists; no dedicated metadata audit this campaign |
| Decoder compatibility (FFmpeg) | B | SW AV1 + H.264/HEVC HW executed at FFmpeg level (F-12); app-level runs absent |
| Decoder compatibility (GStreamer path) | **D** | Runtime DLLs absent on this machine; decodebin AV1/HW selection unverifiable here |

### Playback

| Capability | Class | Basis |
|---|---|---|
| Program Monitor frame delivery | B | F-10 mailbox (tests executed); F-03 starvation fix (compiled-only); preroll fixed in HEAD (historical E2E 120/120 on 2026-12-01 build — dated, not current-build A) |
| Source Monitor | **D** (logic B) | Full panel/controller code + pure-model tests exist; no runtime playback/scrub audit this campaign |
| Seeking / preroll promotion | B | Deterministic tests present; execution compiled-only this campaign |
| Scrubbing | B/D | F-03/F-10 residuals (≤1-build lag, ≤1-vsync deferral) unmeasured live |
| A/V synchronization | **D** | Drift/lead logic source-verified only; no sync measurements this campaign |

### Timeline

| Capability | Class | Basis |
|---|---|---|
| Editing ops + state reconciliation (EA-03) | B | Facade tests 31/31 executed; live failure-injection run absent |
| Drag/drop (EA-04) | B | Contract 7/7 executed; live drag absent |
| Trim/split at speed/reverse (F-01) | B | Rust 300/300 + TS executed; visual live confirmation absent. Keyframed-speed curves: **C** (static-rate only) |
| Keyframes (EA-05) | B | 6/6 + 19/19 executed; live keyframe edit absent |

### Effects and compositing

| Capability | Class | Basis |
|---|---|---|
| CPU/GPU effect execution | B | F-07 math-compared; F-08-Alias pinning incl. real-adapter crate tests; no rendered app pair compared |
| Masks / qualifier / tracker / wheels / curves / lens cards | **C** | **F-05 verified CURRENT:** all six color cards still discard `params`/`onUpdate` (`_params`/`_onUpdate`, spot-checked this session) — edits from these cards do not reach state |
| Transitions | B | F-08 inventory: shared path, loud-fail on CPU-only export |
| Captions | **C** | Recordly captions: no render path today, documented CP-5 in `caption-to-clip.ts:5` (UI copy must not imply support). Timeline captions shared in F-08 inventory (B) |
| Visual correctness (preview≡export pixels) | **D** | General parity explicitly not established (F-08 + follow-ups each closed one defect; fi-echo/fi-long-shadow equivalence and box-vs-Gaussian blur unproven) |

### Audio

| Capability | Class | Basis |
|---|---|---|
| Playback graph / export mixer equivalence | B | Shared evaluation; F-08-Audio pan defect fixed, `ner-audio` 114/114 executed |
| Fades / volume / pan | B | Pan executed-test-backed; keyframed pan lanes **C** (do not exist in contract) |
| Export preservation (fractional-rate audio math) | B | EA-02 integer sample math executed |
| Live listening / null comparison | **D** | Never performed |

### Export

| Capability | Class | Basis |
|---|---|---|
| Snapshot consistency (queued export) | B | EA-01 freeze implemented; tests compiled-only (DLL blocker) |
| Rendering / encoding / muxing (fractional FPS) | B | EA-02 executed across protocol/muxer/runtime/TS; frame inspection absent. Separate playback export chain still integer-FPS: **C** |
| A/V integrity of outputs | B/D | Unit-level; no packaged-app export artifact audited end-to-end |
| Packaging (ZIP/MSI) | **C** | F-04 fail-fast script fixed (Pester 15/15); real MSI compile unproven (no WiX), FFmpeg PATH-discovered unpinned |

## 2. Headline counts

- **A (runtime verified in actual app, current build): 0 areas.** Machine-level
  executed probes exist (FFmpeg decode, GPU-adapter crate tests) but are not
  application runtime proof.
- **B:** the large majority of implemented behavior — source-fixed with
  executed unit/contract tests.
- **C:** F-05 cards, Recordly captions, keyframed-speed split/trim, separate
  integer-FPS playback export chain, packaging proof, AV1 HW opt-in (dropped
  by F-12), F-11 priming (disabled).
- **D:** Source Monitor runtime, A/V sync measurements, GStreamer path,
  general pixel parity, sustained 4K playback, packaged-GUI workflow.

## 3. Genuinely unresolved release blockers

1. **No end-to-end runtime qualification exists.** Import → edit → play →
   scrub → export has never been demonstrated in the packaged application
   on the current tree. This is the release gate itself.
2. **Working tree is uncommitted (145 porcelain entries)** and no release
   artifact has been built from the current tree. Nothing remediated this
   campaign is in a committed, reproducible state.
3. **Release packaging unproven end-to-end:** MSI compile never executed
   (no WiX on this machine); bundled FFmpeg is PATH-discovered and
   unpinned (version/provenance drift risk) — F-04 residuals.
4. **F-05 is a live functional defect:** six color-workspace cards discard
   their props (verified current). Color grading via wheels/curves/lens/
   mask/qualifier/tracker does not edit state. (Excluded from earlier
   workspace-scoped fixes by design; still open.)
5. **Test execution environment blocked:** GStreamer runtime DLLs absent
   machine-wide → shell/decoder suites for EA-01, F-03, preroll, F-11,
   F-12, demotion are compiled-only. Evidence debt, not a product defect —
   but release confidence cannot exceed compiled-only for those paths.
6. **Premium-format ceiling:** heavy/4K/AV1 playback is decode-bound
   (historical captures); AV1 HW decode unavailable on target-class GPUs
   (executed); GStreamer path unverified. Any release claim of smooth 4K
   AV1 playback is currently unsupported.

## 4. Runtime-only qualification gaps (accepted fixes needing A-evidence)

Not reopened defects — each needs one live observation on current build:
EA-01 queued export while editing · EA-02 fractional-rate frame inspection ·
EA-03/04/05 failure injection (drag/keyframe/dispatch) · F-01 speed/reverse
split-trim visuals · F-03 continuous-edit responsiveness · F-10 live
playback/scrub/resize/teardown incl. hidden-window rAF · F-08 rendered
preview/export pair + audio listening/null compare · F-07 GPU device parity
run · F-08-Alias donor pixel output live · F-09 live relink · F-12/demotion
live AV1/HW-failure transitions (needs failing HW config) · preroll on
current build · alias-frame CPU-routing cost measurement.

## 5. Known limitations (C, consolidated)

F-05 cards inert · Recordly captions unrendered (CP-5) · keyframed-speed
split/trim static-rate only · AI `trim_clip` linked-sync display-only ·
integer-FPS playback export chain · fi-echo/fi-long-shadow equivalence
unproven · box-vs-Gaussian blur approximation · alias effects CPU-routed
(perf cost) · speculative prime rendering disabled (F-11, by design) ·
AV1 HW opt-in dropped (F-12) · general streaming demotion now implemented
but unexercised live · single-frame HW retry waste · decode-bound 4K/AV1
ceiling · keyframed pan nonexistent · ≤1-vsync mailbox deferral ·
preview lag ≤1 build during edit gestures.

## 6. Prioritized next three independent tasks

1. **PRG-02 — Packaged-app runtime qualification (workflow vertical slice).**
   Build the current tree packaged, run one golden workflow end-to-end
   (import incl. moved-media relink → timeline edit incl. speed clip →
   play/scrub/seek → queued fractional-FPS export → inspect output A/V),
   recording A/B/C/D per step. Prerequisite inside task: restore GStreamer
   runtime so shell suites execute. Converts the largest B/D mass into
   evidence and is the only path to a defensible release decision.
2. **PRG-03 — F-05 color-card props fix.** Wire the six discarded
   `params`/`onUpdate` cards into state (the sole confirmed open functional
   defect in the matrix), with focused tests. Small, bounded, user-visible.
3. **PRG-04 — Release-build rehearsal.** Pinned FFmpeg provenance +
   execute the F-04 script end-to-end including a real MSI build (WiX
   provisioned), then install-and-smoke the artifact. Closes blocker 3.

Explicitly not recommended next: more isolated source defects (backlog is
now mostly residuals/qualification), F-11 activation (evidence gates in its
report), or environment repair as a standalone task (fold into PRG-02).

## 7. Qualification of this assessment

Investigation only. No source changed, no tests run, no environment
modified, no commits. Classifications rest on the master record/report
evidence cited per row plus the spot-checks noted; anything not traceable
to that evidence is marked D rather than inferred.
