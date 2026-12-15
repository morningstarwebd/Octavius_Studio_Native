# TXT-032B — Option A shared Rust painter correction (implementation report)

Approved ruling (TXT-032A): all eligible stroke layers preserved, composited
widest-first / narrowest-last, distinct-width layers visible as nested
rings; multi-layer IR and TXT-013 retention retained; no first/last-only
selection. This slice implements exactly that, in the shared Rust painter
selection only.

## Baseline and scope

- Frozen baseline `a6321bcd6a48` (152 files, BUILD_ID
  `pV_xUTIB_ZIUWzPg3GrrM`, ledger 235, golden `75EC58B5…CD7C2`) verified
  PASS before editing; slice freeze `e437b9367664`. Snapshot:
  `evidence/TXT-032B-baseline-identity-a6321bcd6a48.json`.
- Diff (4 files, +158/−2):
  - `text_renderer/word_run.rs` — new `sort_strokes_for_paint` helper
    (stable descending-width sort) with the tie-break rule documented from
    existing authored-order semantics: **equal widths keep authored
    relative order (stable sort); last authored equal layer paints last —
    identical geometry, deterministic.** No authored/IR data mutated.
  - `text_renderer/pipeline.rs` — sort at stroke selection (`strokes` vec
    → `CachedDirect` → PASS 2 paint loop).
  - `text_renderer/layout.rs` — sort at stroke selection (→
    `render_word_with_font` paint loop). Single caller verified.
  - `text_renderer/tests/phase_h_effects.rs` — 6 new `txt032b_*` tests.
- Untouched: IR builder/retention, word_resolve slot, clip/typography eval,
  TS sources (browser parity out of scope), golden/spec/certification.

## Red-first evidence (pre-fix)

`cargo test -p ner-evaluation txt032b`: **3 failed / 3 passed**
(`evidence/TXT-032B-red.log`):
- ascending `[blue3, yellow6]`: FAIL — blue = 2px anti-alias fringe
  (assert ≥20px ring). Descending reference in same harness: blue=121px.
- three distinct widths `[red2, yellow5, blue3]`: FAIL — narrowest covered.
- border-appended `[blue3, yellow6, magenta2]`: FAIL — blue covered.
- Pins passing pre+post: descending both-visible, equal-width
  deterministic last-authored-wins, single-layer unchanged.

## Post-fix unit results

- `txt032b`: **6/6 PASS** (`evidence/TXT-032B-green.log`).
- Full `ner-evaluation`: **414 lib + 87 + 2 + 4 + 14 + 3 PASS, 0 fail**.
- Named groups: TXT-013 retention 10 PASS; TXT-022-name filter 5 PASS;
  TXT-024-name filter 10 PASS (full-suite green covers all three families).
- Golden `caption_template_suite_resolves`: ok, spec hash unchanged
  `75EC58B5…CD7C2` (no regeneration; suite has no multi-layer stroke case).
- Certification verify: PASS byte-for-byte (single-layer stroke fixture
  unaffected, as predicted); final.mp4 hash `FB9FA844…` unchanged.
- QC gate TXT-032B: PASS (regressions=0). TS focused incl.
  `txt032a-stroke-layers`: 24/24 PASS; tsc clean.
  (`check` scope FAIL structural, B4 kept separate.)

## Native + export pixel verification (post-fix)

Identical fixtures/thresholds to TXT-030/TXT-031 (HD native 1920×1080
`render_monitor`; export 640×360@30 decoded @1000 ms):

| Surface | Fixture | Red | Blue | Yellow | Greenish |
|---|---|---|---|---|---|
| Native HD asc `[blue3,yellow6]` | typo-grid | 567 | **31** | 39 | 152 |
| Native HD desc `[yellow6,blue3]` | typo-grid-desc | 567 | **31** | 39 | 152 |
| Export asc | typo-grid.mp4 | 576 | **16** | 13 | 958 |
| Export desc | typo-grid-desc.mp4 | 576 | **16** | 13 | 958 |

- Ascending and descending authored orders now produce **byte-identical**
  native frames (rgba SHA `176B0ED7…` both) and **identical MP4 files**
  (SHA `E5853337…` both) — paint order depends only on widths, not
  authored order. Distinct-width layers visible as nested rings on both
  surfaces (visual crops preserved; `evidence/TXT-032B-pixels.log`).
- Pre-fix baselines for contrast: native asc blue=0/yellow=70 (TXT-030),
  export asc blue=0/yellow=57 (TXT-031). F1/softFocus/audio exports
  re-ran exit 0, 150 frames each, measures unchanged (single-layer stroke).

## Dimension verdicts (kept separate)

| Dimension | Verdict | Basis |
|---|---|---|
| Source | PASS | Diff confined to helper + 2 selection sites + tests (4 files) |
| Unit | PASS | txt032b 6/6; ner-evaluation full PASS; TXT-013/022/024 groups PASS |
| Contract | PASS | Golden ok + hash unchanged; certification byte-for-byte PASS; QC gate PASS |
| Integration | PASS | Both painter paths (pipeline PASS2 + layout word_run) verified via shared selection sort; export pipeline end-to-end re-runs |
| Browser | PARTIAL | Carried TXT-029 verdict; TS single-slot first-layer behaviour unchanged (out of scope, documented degradation) |
| Native | PASS (library) | HD asc==desc identical frames, both rings visible. Tauri GUI session still NOT TESTED (N3/N4 carried) |
| Visual | PARTIAL | Agent-inspected crops + measures; independent inspection pending |
| Export | PASS | Actual MP4s: asc==desc identical files, blue ring present decoded; containers/audio unchanged |
| Performance | NOT TESTED | No perf criteria run |

## Approval record

- **User assessment accepted (post-implementation):** TXT-032B accepted as
  implementation-complete at the reported evidence levels, dimension
  qualifications intact (Browser/Tauri GUI/Visual PARTIAL or NOT TESTED as
  tabled; Performance NOT TESTED). N1 correction stands on native-library
  and export paths; browser single-slot degradation is a separate path,
  not a reason to reopen the painter correction.
- Recommended next step (not started): TXT-032C browser-parity
  investigation (intentional limitation vs parity defect; nested-ring
  representation options; regression impact) — requires separate explicit
  authorisation. TXT-032 lifecycle remains open.

## Carried-forward items

N1: **corrected on native library + export surfaces** per Option A ruling.
Browser multi-layer rendering remains single-slot first-layer (documented
CSS degradation, separate future decision). B1, B2, B3 (see close record),
B4, N2, N3, N4 unchanged. TXT-032 lifecycle not started.
