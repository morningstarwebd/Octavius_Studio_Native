# TXT-032D — Browser multi-layer stroke correction (implementation report)

Implements APPROVED D1–D3 (TXT-032C approval record) under Option A
semantics (TXT-032A ruling): all eligible stroke layers preserved and
composited widest-first, distinct-width layers visible as nested rings.
TXT-032B Rust painter untouched; golden unchanged, no regeneration.

## Baseline and diff

- Baseline `edaa0dd85f4f` (157 files, BUILD_ID `pV_xUTIB_ZIUWzPg3GrrM`,
  ledger 255) verified PASS before editing; snapshot
  `evidence/TXT-032D-baseline-identity-edaa0dd85f4f.json`.
- Close identity `0311537b6b40` (158 files, BUILD_ID
  `FChhENa3OSYRLQt77Mnxk` — production rebuild required for CDP evidence);
  diff vs baseline confined to 10 in-scope files (7 src, 2 tests,
  contracts.json). No Rust/spec/migration changes.

## Implementation

1. **Shared resolver** `resolveStrokePaintLayers` (`player/styles/part_01.ts`,
   re-exported via `styles/index.ts`): all eligible layers (kind enabled,
   per-layer `enabled:false` excluded, width>0), opacity-folded colours,
   genuine border (`borderWidth>0`) appended as a layer (D2 — width-0
   neutralised carrier never appears), stable width-descending sort
   (D1 tie = authored order). `calculateTextStyles` single-slot return
   unchanged (first-eligible authored, existing pins hold).
2. **Dock** (`caption-preview.tsx`): `buildWordStrokeLayers` (per-word
   override else clip-level shared resolver). >1 layers → grid-stacked
   copies inside the existing word wrapper: shadow copy (if any) →
   stroke copies widest-first (transparent fill, `aria-hidden`,
   `pointer-events:none`) → fill copy. Wrapper carries border/transform/
   opacity/cursor/handlers; copies inherit identical text metrics via
   shared padding/font picks. **Inheritance fix found in qualification:**
   fill/shadow copies and wrapper explicitly set
   `WebkitTextStroke: "0px transparent"` — otherwise the container's
   single-slot stroke inherits and overpaints copies (proven by first
   CDP run: asc yellow=0; fixed and re-proven). ≤1 layer: legacy path
   unchanged. Outline wrapper composes outside the grid stack.
3. **Animation cards** (`TextAnimCard`, `AnimCard`): same layered copies
   inside the animated word span (animation transform/opacity on the
   outer span, copies move together); widths scaled by tileFont/clipFont
   (`resolveAnimPreviewStrokeLayers` in `animation-preview-style.ts`).
4. **D3** (`clip-compat.ts`): `readStroke` surfaces first **eligible**
   layer; `textStrokePatch` edits the first-eligible index (fallback 0
   when none eligible), all other layers verbatim (TXT-019 preservation
   intact; one existing test expectation updated under the ruling).
   Rust canonical slot untouched (no rust diff).

## Red-first → green

- Pre-fix: `txt032d-stroke-resolver` 12/12 FAIL (resolver absent + D3
  literal-first behaviour). Post-fix: **64/64 TS PASS** (txt032d 12,
  txt032a 3, txt032c 9, clip-compat-layers incl. updated D3 expectation,
  legacy-migration, header-shorthand, text-canonical-writers); tsc clean.
- Rust regression proof (untouched code): ner-evaluation full suite green
  in TXT-032B; this slice re-ran golden + certification: both PASS,
  golden hash `75EC58B5…` unchanged, certification byte-for-byte PASS.
- QC gate TXT-032D: PASS (regressions=0). `check` scope FAIL structural
  (B4, separate).

## Browser runtime + pixel evidence (rebuilt build, CDP)

Dock variants (evidence `TXT-032D-dock.json`, screenshots per variant):

| Variant | DOM | Pixels in dock word crop |
|---|---|---|
| asc [blue3, yellow6] | copies yellow6+blue3, aria-hidden, pe:none, same bbox ±1px | blue 110, yellow 6 strict / 27 loose, red 70 |
| desc [yellow6, blue3] | identical copies | **identical screenshot SHA** `21C6D1FE…` (blue 110, yellow 6/27) |
| equal [blue4, yellow4] | copies blue4 then yellow4 (DOM last = on top, D1) | blue 104, yellow 21/46 (AA-fringe mixture at dock scale; order proven by DOM/computed) |
| single / disabled-first / border-only | legacy single span, no copies | unchanged behaviour |
| both-present (canon blue3 + border5 magenta) | copies magenta5+blue3 width-sorted | magenta 41, blue 147 (D2) |

- Asc≡desc byte-identical screenshots post-fix (authored order no longer
  affects browser output) — the browser analogue of TXT-032B native/export
  identity. Yellow strict counts are low because at dock scale the outer
  band is ≈0.5px (AA-dim); loose threshold (27px) and DOM computed styles
  confirm presence. Magenta counts in asc/desc crops are red×blue AA
  fringe, not a layer (no magenta layer in those fixtures).
- Selection: click on word wrapper → selection border
  `rgb(78,161,255)` in **all 7 variants** (hit-testing intact through grid
  stack; copies pointer-events:none).
- Performance (recorded, not qualified): DOM nodes 1054 (multi) vs 1050
  (single) = +4 nodes; per-variant probe elapsed ≈15.5s both paths
  (dominated by fixed sleeps; no measurable regression signal). Formal
  perf qualification remains NOT TESTED.

## Dimension verdicts (kept separate)

| Dimension | Verdict | Basis |
|---|---|---|
| Source | PASS | Diff confined to 7 in-scope TS files + tests; Rust/golden/spec untouched |
| Unit | PASS | TS 64/64 incl. red-first resolver suite; tsc clean |
| Contract | PASS | Golden ok + hash unchanged; certification PASS; QC gate PASS |
| Integration | PASS | Dock + both animation cards render layered rings; D3 bar reads/patch aligned |
| Browser | PASS (dock/cards) | Multi-layer rings in real app CDP evidence asc≡desc; player monitor text remains B2 (no browser text surface — carried, unchanged) |
| Native | PASS (carried) | TXT-032B library PASS stands; Tauri GUI still NOT TESTED (N3/N4) |
| Visual | PARTIAL | Agent-inspected crops + pixel counts; independent inspection pending |
| Export | PASS (carried) | TXT-032B export PASS stands (Rust untouched) |
| Performance | NOT TESTED | Node/elapsed observations only |

## Approval record

- **User assessment accepted (post-implementation):** TXT-032D accepted as
  successful at reported evidence levels; D1–D3 compliant; browser N1
  corrected on dock/cards; fill-copy inheritance defect found in
  qualification, fixed and re-proven. Dimension qualifications stand
  (Visual PARTIAL, Performance NOT TESTED, Tauri GUI NOT TESTED, B2 open).
- Recommended next (not started): final TXT-032 lifecycle qualification
  focused on independent visual inspection + measured multi-layer
  performance. Tauri GUI remains separate (N3/N4). TXT-032 overall
  lifecycle awaits final disposition. Workstream NOT promoted to fully
  certified.

## Carried forward

B1 (fontSize/fill controls still not driven in any runtime), B2 (browser
monitor text surface), B4 (scope structural), N2 (timed colour semantics),
N3/N4 (Tauri GUI prerequisites). Browser-path N1 discrepancy: **corrected**
for dock + animation cards per D1–D3. TXT-032 lifecycle remains separate.
