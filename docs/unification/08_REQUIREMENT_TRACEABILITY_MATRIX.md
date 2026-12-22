# 08 - Requirement Traceability Matrix

**Purpose:** every normative requirement maps to its owning document, workstream, finding IDs and verification gate. A requirement with no gate, or a finding with no requirement, is a gap - not an assumption.

**Reading the matrix:** `Owning document` is where the requirement is defined; `Workstream` is who implements; `Findings` are the register IDs it closes (may be empty for new requirements); `Gate` is the evidence that proves it (`05_VERIFICATION_GATES.md`).

| Req | Requirement | Owning document | Workstream | Findings | Verification gate |
|---|---|---|---|---|---|
| RQ-01 | One time-conversion authority with precision and rounding policy | 02 C1 | W2 / S3 | D-07, D-22 | Golden conversion matrix (8 rates), wire error ≤ 0.5 µs, frame-boundary stability |
| RQ-02 | Three-level media registry (Blob / Asset / Reference) | 02 C2 | W4 / S4 | MEDIA-N1, MEDIA-N4..N7 | Reopen round-trip preserving every field |
| RQ-03 | Reference-driven deletion and garbage collection | 02 C2 | W4 | D-24 | Delete + GC frees bytes only when unreferenced |
| RQ-04 | Transactional import - no orphans, no partial assets | 02 C2 | W4 | - | Failed import leaves no bytes or rows |
| RQ-05 | Analytical semantic oracle, independent of both backends | 02 C3 | W1 / S1 | - | Red-over-blue and extended fixtures on CPU/RGBA8/FP16 |
| RQ-06 | Compound clips keep group semantics | 02 C3, 06 §3.3 | W1 | D-01 | Group fixture: overlapping children, parent opacity/transform/mask |
| RQ-07 | Hidden video contributes no pixels; muted audio none | 02 C3 | W1 | D-02 | Hidden/muted fixture in preview and export |
| RQ-08 | Opacity applied exactly once | 02 C3 | W1 | REND-N1 | Per-clip-type mean-alpha fixture |
| RQ-09 | One generated capability source, verified against executors | 02 C4 | W1 | D-16, REND-N7 | Exhaustive round-trip + executor registration + dispatch resolution |
| RQ-10 | Preview and export share one render specification | 02 C3, 06 §7 | W1 / W3 | D-17, PREV-N1 | Same oracle on both consumers |
| RQ-11 | Delivery validation proves content, codec, container, audio | 02 C3, 06 §7.3 | W3 | D-15, EXPORT-N1 | Positive + negative fixtures (wrong codec/container/content/audio) |
| RQ-12 | Advertised output formats produce real artifacts | 06 §7.2 | W3 | D-12 | Per-format matrix: pattern, format, frame count, dimensions, content, audio |
| RQ-13 | Explicit oversized-frame state machine | 02 C3 | W6 | PREV-N1 | 1080p delivery, one oversized at a time, absolute budget, consumer disconnect |
| RQ-14 | Locked tracks are never modified indirectly | 04 W2 | W2 | D-03 | Full move-set validation on a three-track fixture |
| RQ-15 | Undo and redo declined during a batch | 04 W2 | W2 | D-04 | History depth and redo test for both operations |
| RQ-16 | Track flags survive ripple delete | 04 W2 | W2 | D-05 | Soloed track with effects unchanged |
| RQ-17 | A failed history entry cannot wedge history | 04 W2 | W2 | D-06 | Failing delta over a three-entry stack |
| RQ-18 | IDs reconcile; unknown-ID delete declines | 02 C6 | W2 | TL-N01 | Split → delete → hydrate does not resurrect |
| RQ-19 | Parity harness covers every mirror semantic and outcome | 04 S5 | W2 | D-07 and the expanded set | Expanded replay with no canonicalization of tested fields |
| RQ-20 | Versioned project document, unknown fields preserved or rejected | 02 C5 | W4 | D-29 | Unknown-field read-and-resave round-trip |
| RQ-21 | VCS snapshot, disk and memory agree canonically | 02 C5 | W4 | VCS-N2 (NEW-02) | Hash instrumentation after each publication step |
| RQ-22 | VCS is reachable and qualified, or explicitly removed | 02 C5 | W4 | D-27, D-28 | VCS product-path test; Ctrl+S saves |
| RQ-23 | Store replacements check expected revision | 02 C5 | W4 | D-30 | Restore-during-edit race |
| RQ-24 | Recovery session rebound and closed on project switch | 02 C5 | W4 | D-31 | Project-switch test |
| RQ-25 | Preview and export share one streaming audio path | 02 C7 | W5 | D-19, D-20, AUDIO-N1, AUDIO-N6 | Continuity golden across a window boundary; device formats |
| RQ-26 | Real-time callback safety | 02 C7 | W5 | - | No allocation/lock/FS in callback (code audit + stress) |
| RQ-27 | One lifecycle owner for workers and Chromium | 06 §11 | W7 | D-32 | Repeated start/stop leaves nothing behind |
| RQ-28 | Decode marker cleared when its PID is dead | 06 §11 | W7 | D-33 | Marker liveness test |
| RQ-29 | One reconcile, off-thread, with a readiness boundary | 06 §11 | W7 | D-34 | Single-reconcile assertion; no cache use before ready |
| RQ-30 | Shutdown timeout is a visible failure, never false success | 06 §11 | W7 | D-32 | Timeout diagnostics test |
| RQ-31 | CI runs the real release qualification | 06 §16 | W8 | D-41 | CI configuration review |
| RQ-32 | Bootstrap integrity, SSRF binding, CSP, bounded AI | 06 §13 | W8 | D-36, D-39, D-40 | Tampered archive, DNS-rebinding fixture, CSP review |
| RQ-33 | Legal obligations for shipped components only | 06 §13 | W8 | D-37 | Licence checklist (no FilmCraft restoration) |
| RQ-34 | Performance measured on reproducible workloads and the declared minimum hardware | 06 §10 | All | - | Recorded workload, hardware profile, method per metric |
| RQ-35 | No working functionality lost; no test weakened | 06 §12 | All | - | Full suites; preservation review |
| RQ-36 | Integrated application passes scenarios A-F | 06 §15-16 | All | - | Programme-wide acceptance gate |
| RQ-37 | Frame conversion has a complete error proof and preserves containment semantics | 02 C1 | W2 / S3 | D-07, D-22 | Retained script: complete 1.7383 µs bound, exact rational containment, `Certain`/`Ambiguous` set always containing the true frame, negative preroll, runtime rate validation; the +2 µs bias is a failing negative fixture |
| RQ-38 | Colour sources are decoded by declared transfer, matrix, range, bit depth and chroma siting into one working space | 02 C3 | W1 | REND-N1 | Script part B: independent literals, BT.601/709 primary round-trips, limited/full at 8/10/12-bit, siting fixtures, unsupported rejection |
| RQ-39 | FP16 acceptance is a full numerical contract, not a [0,1] LSB rule | 02 C3 | W1 | REND-N1 | Script part C: bit-pattern-derived ULP distances, subnormal→normal, both signs, max finite, overflow threshold vs domain limit, alpha endpoints, NaN/Inf; RGBA8 independent; tolerance is not parity proof |

## Coverage checks

- Every register ID appears in `00_MASTER_UNIFICATION_CHECKLIST.md` §E (89/89), whether or not this matrix names it in a grouped requirement.
- Every requirement above names at least one gate.
- Findings without a detailed requirement remain owned through their checklist row; they are not dropped.

VERDICT: PASS - every normative requirement is traceable to an owner and a gate; every register finding is individually listed.
