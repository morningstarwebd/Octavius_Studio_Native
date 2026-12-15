# TXT-043 — Dock layout correction (implementation)

Baseline `224766db00c6` (ledger 349); freeze identity `3ba963c11efd`.
Red-first: `tests/txt043-layout-rows.test.ts` (6 tests: greedy wrap,
mandatory authored segments, segment-internal wrap, overlong word
intact, empty/single, exact-fit) run failing before implementation.

## Change

- `render/shared/caption-layout.ts`: new pure
  `breakWordsIntoRows(words, lineBreaks, maxWidthPx, measure)` —
  authored `lineBreaks` are mandatory segment boundaries; greedy
  wrap within segments at box width; overlong words stay intact.
- `caption-preview.tsx`: wordRows now produced by the shared breaker
  with a canvas measurer (scaled font from TXT-042 shared style +
  per-word span padding) against box width
  `(details.width || 600) * scale`; row `flexWrap` → `nowrap`.
  Panel width no longer decides breaks; existing fitScale shrink
  handles any residual overflow. Estimated-height heuristic unchanged.

## Evidence

- Unit: txt043 (6) + txt042 + parity + txt032d suites all pass;
  `tsc --noEmit` exit 0.
- Browser (rebuilt production build, BUILD_ID `uj7fjh77yNPG1kNgwY0re`,
  CDP): long-line fixture → linesByY **4**, rowCount **4**,
  in-page box-width prediction **4** (pre-fix TXT-039: 3 visual
  lines, rowCount 1). Authored-break fixture → 2 rows unchanged.
  (`evidence/TXT-043-browser-check.json`, screenshots
  `TXT-043-longline.png`, `TXT-043-authored.png`.)
- Golden unchanged (no Rust/spec files touched; hash verified at close).

## Exclusions honoured

No content-derivation (044), history (045), control (046), sync
(047), export (048), compositor, or resolver-default changes.
