# TXT-039 — Defect inventory

Investigation only at baseline `1d554e056283` (slice identity
`68882d2bf067`, BUILD_ID `nWT_lcJBA7sdkj8EZ5D5-`). Surfaces:
**dock** = browser/GUI CaptionPreview (TS), **cards** = Animations
gallery tiles, **monitor-N** = native Tauri monitor, **monitor-B** =
browser monitor (absent surface, TXT-036), **export** = Rust
`run_export_job` frames. Status per dimension uses
PASS/FAIL/PARTIAL/NOT TESTED; reproduced = runtime-driven this slice.

## D039-01 — Dock wraps authored single line at panel width

- **Severity:** Medium. **Status:** FAIL (dock), reproduced.
- **Repro:** Seed `ONE TWO THREE FOUR FIVE SIX SEVEN EIGHT`, fontSize
  80, no `lineBreaks`; select in dock. Rendered: **3 visual lines**
  (`linesByY=3`, Y 232/272/312) inside 1 authored row (`rowCount=1`).
- **Expected:** Dock line placement matches the caption's render
  width (monitor/export box), not the dock panel width.
- **First divergence:** Layout. `caption-preview.tsx:487`
  `maxWidth:"100%"` + `:521` `flexWrap:"wrap"` in a narrow panel;
  canonical text/words correct in storage.
- **Surfaces:** dock FAIL; monitor-N/export NOT TESTED for this
  fixture (different width contexts — parity risk, TXT-036 R5).
- **Evidence:** `TXT-039-C-longline.png`, audit probe
  `line_layout_long`.

## D039-02 — Empty `words[]` renders only first token in dock

- **Severity:** Medium. **Status:** FAIL (dock), reproduced.
- **Repro:** Seed `text="HELLO WORLD"`, `words=[]`; dock renders
  `["HELLO"]` only (supplementary probe, attempt 1).
- **Expected:** Full authored text renders.
- **First divergence:** Word derivation. `caption-preview.tsx:139-148`:
  non-empty `words` wins; empty-words fallback synthesizes only
  `t.split(/\s+/)[0]`.
- **Surfaces:** dock FAIL; cards/monitor/export use their own word
  derivation (Rust builder reads text) — cross-surface mismatch risk.

## D039-03 — Redo does not restore undone edit

- **Severity:** Medium-low. **Status:** FAIL, reproduced.
- **Repro:** Size 80→81 (button) → Ctrl+Z → 80 (undo works) →
  Ctrl+Shift+Z → stays 80; Ctrl+Y → stays 80.
- **Expected:** Redo restores 81.
- **First divergence:** Interaction/history layer (after canonical
  dispatch; storage correctly reverted by undo, redo never applied).
- **Surfaces:** editor (all). Regression test needed at engine level.

## D039-04 — Native monitor frame stale after storage-seeded edit

- **Severity:** Medium (hypothesis). **Status:** PARTIAL, carried
  from TXT-035 (not rerun in 039).
- **Repro (TXT-035):** Storage-seeded B1/96/`#00ff00` stuck after
  reload; monitor at mid-clip showed prior `New Text` frame
  (0 green px, `TXT-035-monitor-pixels.json`). UI-edit sync path on
  native was not conclusively isolated (multi-clip selection
  ambiguity).
- **Expected:** Monitor renders current canonical state at playhead
  immediately (correctness contract).
- **Hypothesis:** Shell project snapshot updates on dispatch/revision
  events, not on external localStorage writes; scrub dedup by
  (playhead, revision) may also skip (`native-preview-scrub.ts:153,219`).
- **Surfaces:** monitor-N FAIL-observed/PARTIAL; dock unaffected.

## D039-05 — Implicit defaults differ from absent canonical values

- **Severity:** Low. **Status:** PARTIAL (deterministic, documented).
- **Repro:** Fixture with `fontFamily/fontWeight/textDecoration/
  letterSpacing/textAlign` absent → dock computed `Inter`/`400`/
  `none`/`normal`/center-justify. Explicit controls matched.
  **Phantom italic NOT reproduced** (absent → `normal` everywhere).
- **Sources:** `part_01.ts:417,440-443` defaults; dock center default
  `caption-preview.tsx:482`; factory always writes `textAlign:center`,
  stroke, active/appeared colors (`caption-clip-factory.ts:65-84`).
- **Surfaces:** dock observed; export/card resolver defaults NOT
  TESTED this slice (coherence risk).

## D039-06 — Face/weight picks silently clear italic

- **Severity:** Low. **Status:** Hypothesis (source-proven, runtime
  not isolated).
- **Trace:** Weight-face click writes `fontWeight` **and**
  `fontStyle:"normal"` (`text-section.tsx:393-395`); Format Bold
  toggle dual-writes weight+style (`format-section.tsx:67-76`,
  preserves italic only via pressed-state readback). Plausible
  mechanism for reported italic appearing/disappearing.
- **Also:** `Elegant` preset chip previews italic but applies
  `fontStyle:"normal"` (`text-section.tsx:45`) — misleading preview.

## D039-07 — Retokenize normalizes whitespace and reassigns timing by position

- **Severity:** Low. **Status:** PARTIAL (by-design heuristic,
  documented in source).
- **Trace:** `caption-text.ts:31-33` splits on `\s+` (runs collapse);
  `:107-119` timestamps inherited by index position. `details.text`
  stays exact; rendered `words[]` loses spacing intent and inserted
  words shift predecessor timings (timed highlight drift).

## D039-08 — Dock does not animate during playback (parity expectation)

- **Severity:** Info (by design, TXT-033 N2 confirmed). **Status:**
  PARTIAL-by-design.
- **Evidence:** Dock word transform `none`/opacity 1 across all
  samples while playing (`animation_play_sampling`); cards and
  native monitor do animate (TXT-037 sampling, TXT-035 monitor).
  Recorded so parity expectations distinguish surfaces.

## Proven correct (no defect)

Live stationary updates for content (B1→`B2 X9` storage+dock),
size (→96), italic toggle, align-right (storage + row justify);
authored line breaks (2 rows); delete-line sync; selection
isolation (A 80→81, B unchanged 61); undo; persistence reload
(both clips). Export leg for 039 fixtures: **NOT TESTED** (probe
fixtures hardcoded pre-039 set; see roadmap C8).
