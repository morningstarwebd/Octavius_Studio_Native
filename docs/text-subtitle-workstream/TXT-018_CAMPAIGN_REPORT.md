# TXT-018 — Full-system verification campaign report

Identity: `bd94dec79da9` (BUILD_ID `rSThJEOUYtXyQj0t4CFaU`, HEAD
`1b45ba323787`). Implementation-source hash-identical to TXT-017 acceptance
`850e3a72939a` except `contracts.json` intake (hash-diff proven;
`evidence/TXT-018-baseline-identity-850e3a72939a.json`). Protocol:
`TXT-018_PROTOCOL.md`. **No implementation, fixture, golden, preset or
test-expectation changes were made.** Master classifications:
`TXT-018_DISCREPANCY_MATRIX.md`. Deliverables: this report,
`TXT-018_FEATURE_INVENTORY.md`, `TXT-018_DEPENDENCY_MAP.md`,
`TXT-018_DISCREPANCY_MATRIX.md`, `TXT-018_ANIMATION_PARITY.md`,
`TXT-018_FONT_PARITY.md`, `TXT-018_EXPORT_REPORT.md`,
`TXT-018_PERF_REPORT.md`, `TXT-018_EVIDENCE_INDEX.md` (35 artifacts),
`TXT-018_BACKLOG.md`, plus acceptance criteria below.

## What was actually executed (campaign identity)
- TS full suite (362 files): 4016 tests, **4012 pass / 4 fail**, exit 1,
  328.8s (`evidence/TXT-018-ts-full.log`, UTF-16 PowerShell redirect;
  failures extracted `TXT-018-ts-failures.txt`, reproduced in isolation
  `TST-018-ts-rerun3.log`): color-matte×2 (colour undefined), K1 mirror
  count 6≠5, drag-session literal expectation (stale; DI wiring proven
  `timeline-drag-session.ts:124,151`). No text-specific suite failures.
- Rust ner-evaluation: 381 lib + 110 binary PASS (exit 0).
- Golden gate: **62/62 PASS**, fixtures unchanged (no regeneration).
- Real-file export tests: phase×4 PASS, transport parity×13 PASS
  (parity_text_is_exact), typography_e2e PASS (real MP4), muxer formats×4
  PASS, e2e_export×8 PASS; **certification FAIL** (committed hash drift N9).
- Independent export inspection: ffprobe + decoded frames + pixel stats on
  campaign-produced typography_e2e.mp4 (text rasterized, motion present).
- Browser (CDP, prod build, 1600×1000): selection PASS; multi-selection
  banner PASS (broadcast edit NOT TESTED); persistence reload PASS;
  preset-apply/edit-write NOT TESTED (probe sampled, did not click);
  animation cards 8/12 demonstrated motion (sequential-sampling confound
  stated); 120-clip project loads (23 viewport clips, heap 38.3MB).
- TS perf lab: resolver 3.83µs/op; retokenize 50k words 12.0ms.
- Source audits A–E: 5 subagent audits, load-bearing claims spot-verified
  by campaign session reads (D2, D13, header shorthand, double-fold, DI).
- QC gate + ledger: recorded at close (see ledger TXT-018 entries).

## Dimension verdicts (summary; detail in matrix)
| Dimension | Verdict | Basis |
|---|---|---|
| Source | FAIL (open defects D2,D5–D10,D12,D15,N1–N8,N11,N12) | Audits A–E + spot reads |
| Unit | PARTIAL (Rust PASS; TS 4 FAIL non-text) | logs above |
| Contract/Golden | PARTIAL (62/62 PASS; certification FAIL) | golden log, cert log |
| Integration | PARTIAL (daemon export PASS; WS/preview branches partial/not tested) | phase/parity logs |
| Browser runtime | PARTIAL | func/anim probes (preset/edit NOT TESTED) |
| Native runtime | **NOT TESTED** | display-blocked (Audit E proven blockers) |
| Visual/pixel | PARTIAL | dock/cards settled; preset gallery/player campaign-pixel NOT TESTED |
| Export | PARTIAL | real MP4s PASS; fidelity-vs-preview NOT TESTED; cert FAIL |
| Performance | PARTIAL | lab numbers; systematic benchmark NOT TESTED |

## Contradictions found & resolved during campaign (honest log)
1. D10 "Rust covers all names" — QUALIFIED: evaluator complete but bypassed
   for applier-shaped clips (N5, Audit C). Matrix updated accordingly.
2. Tail-summary misreads by campaign session (phase/parity "0 ran";
   TS failure markers garbled by double-encoding) — corrected by full-log
   inspection; harness errors preserved as `TXT-018-INVALID-*`.
3. Animation "static cards" — sampling-phase confound identified; verdict
   downgraded to NOT DEMONSTRATED (not FAIL) for slideLeft/slideRight/popUp/zoomOut.
4. Drag-move TS failure — initially looks like lost wiring; proven stale
   literal expectation (DI injection intact). Behaviour still NOT runtime-tested.

## Final acceptance criteria (for declaring the system finished)
All must hold with evidence at ONE identity; investigator ≠ implementer check advised:
1. Zero P1 backlog items open; P2 items implemented or recorded Unsupported with user-approved disposition.
2. Golden gate 62/62 + mid-animation samples (D14) green with unchanged-fixture provenance diffs reviewed.
3. Full TS suite 0 failures (or each failure dispositioned with proven cause); Rust suites green; certification artifact hashes consistent.
4. Paired pixel evidence per P-fixture: TS dock vs native preview frame vs exported frame at campaign identity, independent inspection recorded.
5. Real-user-path browser pass: preset apply, typography/effects/background edits, multi-select broadcast edit — DOM + persistence read-back.
6. Font cases: non-Inter family + non-400 weight + italic exercised TS→export with byte-identity check; shaping fixtures (kern/ligature/bidi/emoji) verdicted.
7. Animation corpus names demonstrated mid-flight in TS player/dock (or Unsupported recorded) and in exported frames from applier-shaped clips.
8. Native preview + export runs executed (not library-existence claims) with frame evidence; OS-pointer claims only with physical evidence.
9. Performance: export_profile release benchmark + long-timeline/memory pass recorded with numbers.
10. QC gate PASS, build identity verified, ledger append-only intact.

## Limitations (exact)
- No display in environment → Tauri/GPUI preview presentation cannot launch (Audit E blockers 4); native frames NOT TESTED.
- Desktop OS-pointer delivery inaccessible → CDP browser-input evidence only, never OS-pointer verification.
- ~2GB free RAM → production builds need 1536MB heap cap; campaign browser evidence used prebuilt source-identical production build (hash-diff proven), not a fresh campaign rebuild.
- Browser preset-apply/edit-write clicks not executed (probe boundary) → those functional paths rest on unit/contract evidence only.
- Independent visual inspection pending (agent-inspected captures only).
- Export temp artifacts from phase tests cleaned by test harness; typo-e2e MP4 retained + inspected.

**Campaign verdict: INVESTIGATED, PARTIALLY VERIFIED, NOT COMPLETE.**
12 of 15 matrix defects remain open in some dimension; native/visual/export
fidelity legs remain NOT TESTED/PARTIAL. Fixes await per-item authorisation
(`TXT-018_BACKLOG.md`), each red-first under the same protocol.
